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

/// A mounted view has no child until layout first renders it. A partial list
/// cannot answer keyboard navigation or confirm a fallback selection.
fn pending_choices(children: &[crate::WidgetModel]) -> bool {
    children.iter().any(|child| {
        let base = child.base();
        base.transparent
            && ((base.node.is_none() && base.children.is_empty())
                || pending_choices(&base.children))
    })
}

impl Select {
    /// Finds the options in the list (each new one joins it once) and records their paths.
    fn gather_options(&mut self) {
        let (group, options) = (self.group(), self.options.clone());
        let mut rows = std::mem::take(&mut self.rows);
        let mut index = 0;
        if let Some(list) = self.list_mut() {
            options.gather(&mut list.base_mut().children, &group, &mut |_, _, path| {
                if let Some(row) = rows.get_mut(index) {
                    path.clone_into(row);
                } else {
                    rows.push(path.to_vec());
                }
                index += 1;
            });
        }
        rows.truncate(index);
        self.rows = rows;
    }

    /// The cursor follows the selected value until moved, then the highlighted
    /// value across insertions and reordering. A removed choice releases it.
    fn cursor(&self) -> Option<usize> {
        self.highlight
            .get_untracked()
            .and_then(|value| self.options.index_of(&value))
            .or_else(|| self.options.shown_index())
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

    fn awaiting_choices(&self) -> bool {
        self.list()
            .is_some_and(|list| pending_choices(&list.children))
    }

    /// Open the list. Picks a direction (below the trigger, or flipped above when there's no room)
    /// and caps the visible rows to what fits in the viewport; longer lists scroll inside the
    /// panel.
    fn open_list(&mut self) {
        if self.count() == 0 && !self.awaiting_choices() {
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
        self.highlight.set(None);
        // Opening shows the chosen row: the list scrolls to it as a keyboard move would.
        self.by_keyboard.set(true);

        self.size_list();
        self.base.mark_needs_layout();
    }

    fn size_list(&self) {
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
        let Some(list) = self.list() else { return };
        let padding = 2.0 * f64::from(metrics().select.panel_padding.resolve(self.base.font));
        let room = (space_above.max(space_below) - padding).max(0.);
        // The layer chooses the side. Cap the region at a whole option, counting all
        // intervening content (including dividers) in both the height and child count.
        let mut extent_to_show = 0.;
        for (_, count, extent) in self.visual_rows(list).take(MAX_VISIBLE) {
            let height = if extent > 0. {
                extent
            } else {
                count as f64 * f64::from(self.base.font) * metrics().select.row_height_ratio
            };
            if height > room {
                if extent_to_show == 0. {
                    extent_to_show = room;
                }
                break;
            }
            extent_to_show = height;
        }
        let limit = crate::style::Length::Px((extent_to_show + padding) as f32);
        if self.list_height.get_untracked() != limit {
            self.list_height.set(limit);
            self.base.mark_needs_layout();
        }
    }

    /// Map the list's visual order back to the same Choice indices used by pointer and commit.
    /// Gather visits direct children in tree order, so their paths are already sorted.
    fn visual_rows<'a>(&'a self, list: &'a Base) -> impl Iterator<Item = (usize, usize, f64)> + 'a {
        crate::widgets::ScrollRegion::content_extents(list).filter_map(|(index, count, extent)| {
            self.rows
                .binary_search_by_key(&Some(index), |path| path.first().copied())
                .ok()
                .map(|choice| (choice, count, extent))
        })
    }

    fn adjacent_row(&self, down: bool) -> Option<usize> {
        let cursor = self.cursor();
        let mut rows = self.visual_rows(self.list()?).map(|(i, _, _)| i).peekable();
        let first = rows.peek().copied();
        let mut previous = None;
        while let Some(row) = rows.next() {
            if Some(row) == cursor {
                return Some(if down { rows.next() } else { previous }.unwrap_or(row));
            }
            previous = Some(row);
        }
        // A hidden choice has no visual neighbor. Enter from the corresponding end.
        if down { first } else { previous }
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
        let value = self.options.option_at(i);
        if self.highlight.get_untracked() != value {
            self.highlight.set(value);
            self.base.mark_needs_paint();
        }
    }

    /// **The option under the pointer**, asked of the framework: hover is marked along the
    /// target's ancestor chain before an event is delivered, so the row answering `hovered` is the
    /// row the user sees there — never row arithmetic, never a hit-test of this widget's own. A
    /// row scrolled out of the panel is under no point the panel shows.
    fn pointed_row(&self) -> Option<usize> {
        let list = crate::component::area(self, LIST_AREA)?;
        self.rows
            .iter()
            .position(|row| crate::node_at(list, row).is_some_and(|node| node.base().hovered()))
    }

    /// Whether the pointer is over the open list at all — a row, or the list's own scrollbar.
    fn over_list(&self) -> bool {
        self.list().is_some_and(|list| list.hovered())
    }
}

impl Component for Select {
    crate::builders::retain_value!(options);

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

    fn on_layout(&mut self) {
        self.gather_options();
        // Only a complete tree can confirm a value or cursor has disappeared.
        // Before layout, newly mounted views have not rendered their choices.
        self.options.settle();
        if self.is_open() {
            if self.rows.is_empty() {
                self.close();
            } else if let Some(old) = self.highlight.get_untracked() {
                let current = self
                    .options
                    .index_of(&old)
                    .and_then(|i| self.options.option_at(i));
                if current.as_ref() != Some(&old) {
                    self.highlight.set(current);
                }
            }
        }
    }

    /// **The trigger's final place, handed to the list's layer** — after every ancestor has moved
    /// its children (a scrolled page), and before the layer places the list, since a parent is told
    /// before its children.
    fn on_placed(&mut self) {
        if self.is_open() {
            self.size_list();
        }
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
        if let Some(chosen) = self.options.shown_index().and_then(|at| self.choice(at)) {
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
        // Dispatch settles live ranges before routing, sometimes before layout.
        // Match the current options before interpreting a pointer or keyboard index.
        if self.list().is_some_and(|list| {
            list.needs_layout() || list.bound.iter().any(crate::builders::Bound::is_exiting)
        }) {
            self.gather_options();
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
                WidgetIntent::MenuUp | WidgetIntent::MenuDown | WidgetIntent::Activate
                    if self.awaiting_choices() =>
                {
                    Handled::Yes
                }
                WidgetIntent::MenuUp | WidgetIntent::MenuDown => {
                    if let Some(row) = self.adjacent_row(matches!(intent, WidgetIntent::MenuDown)) {
                        self.move_cursor(row, true);
                    }
                    Handled::Yes
                }
                WidgetIntent::Activate => {
                    if let Some(index) = self.cursor() {
                        self.commit(index);
                    }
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
