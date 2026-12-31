//! [`Select`] — a single-select dropdown whose options are [`Choice`](crate::widgets::Choice)
//! children.
//!
//! The first consumer of the overlay layer: while open, its option list paints in the scene's
//! **overlay layer** (on top of everything) and it reports
//! [`overlay_active`](crate::component::Component::overlay_active) so the host routes input to it
//! first — letting it capture clicks on rows that fall outside its own layout bounds.
//!
//! # Composed, not hand-drawn
//! The options are **child components** ([`Choice`](crate::widgets::Choice)), so an option can be
//! anything — a word, an icon + a label, a two-line row with a [`Badge`](super::Badge). `Select`
//! owns only the *chrome*: the trigger box, the chevron, the panel, the keyboard cursor, the
//! scrollbar. Each row draws itself.
//!
//! The trigger shows the chosen option **itself**, icon and all. The option lives in the list — a
//! component is laid out in exactly one place — so the trigger draws an *image* of its content with
//! [`PaintCx::with_translate`](crate::component::PaintCx::with_translate), translated from the list
//! into the trigger. The row's chrome is not echoed: the trigger's own box is its chrome.
//!
//! # Where the rows live
//! The options are the children of a [`ScrollRegion`](super::ScrollRegion) — the control's `list`
//! part — inside a light [`Overlay`](super::Overlay) that stays in the control's own flow
//! ([`in_flow`](super::Overlay::in_flow)) for its width only. That is where the control's width
//! comes from: it is as wide as its widest option. Its height is its own, as a native `<select>`'s
//! is: one line (`1lh`) plus its padding and border, whatever the options hold. The chosen option
//! is drawn in the trigger's value slot, one line tall; an option taller than a line is cut there.
//! The overlay hangs the list from the trigger once layout is final
//! ([`anchored_to`](super::Overlay::anchored_to)) — below, flipped above when there is no room —
//! draws its frame on the overlay layer, and leaves the keyboard with the control. The list shows
//! as many whole choices as fit and scrolls the rest itself;
//! closed, the overlay keeps its box in the flow.
//!
//! > **bounds === what is drawn === what is clickable.**
//!
//! The row a press picks is the row the library marks hovered — the list never measures where the
//! pointer is, and never does row arithmetic — so what the user clicks and what they see can never
//! disagree, whatever the rows contain and however tall they are.
//!
//! The chosen option is controlled or uncontrolled, as in React: [`value`](Select::value)
//! takes the caller's value, [`default_value`](Select::default_value) where it starts on its
//! own, and [`on_change`](Select::on_change) hears the user's picks. Honors
//! [`BaseFields::disabled`](crate::component::Base).
//!
//! **Open-list navigation is host-configured, not hardcoded** (`widget-keys-config`),
//! shared with [`ContextMenu`](super::ContextMenu)/[`CommandPalette`](super::CommandPalette):
//! while open the widget is an overlay and responds to the semantic
//! [`Event::Widget`] intents
//! `MenuUp`/`MenuDown` (move the cursor), `Activate` (commit), `Dismiss` (close) — the host
//! resolves the configurable `[keys.widgets]` keys (defaults ↑/`Ctrl+k`, ↓/`Ctrl+j`, Enter,
//! Esc) into it. Only the **closed** trigger keeps raw activation keys (Enter / Space / ↓ open
//! the list), delivered to the focused widget like a button.

use crate::component::{Base, Component, Edge, Event, GridKey, Handled, PaintCx, WidgetIntent};
use crate::layout::metrics;
use crate::style::{Space, SpaceExt as _};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate};

mod builders;
mod rows;

/// The open list's halo, as shares of the theme's glow — `widgets.select.list_glow` and
/// `list_glow_strength`.
fn list_glow() -> crate::widgets::PanelGlow {
    let m = &crate::layout::metrics().select;
    crate::widgets::PanelGlow::new(m.list_glow, m.list_glow_strength)
}
/// Max option rows shown at once; longer lists scroll with a scrollbar.
const MAX_VISIBLE: usize = 6;
/// The open list's name among the control's parts.
const LIST_AREA: &str = "list";
/// The trigger's value slot — the box the chosen option is drawn in — among the control's parts.
const VALUE_AREA: &str = "value";

/// A single-select dropdown over [`Choice`](crate::widgets::Choice) options.
///
/// ```ignore
/// // Sugar — plain text options (each becomes a `Choice::labeled(text, text)`).
/// Select::from(["LOW", "MEDIUM", "HIGH"]).default_value("MEDIUM").on_change(|v| println!("{v}"))
///
/// // Composed — an option is a value plus any content, given as any child is.
/// Select::new()
///     .child(Choice::new("low").child(Flex::row()
///         .child(Icon::new(Glyph::Circle))
///         .child(Label::new("LOW"))))
///     .child(Choice::new("high").child(Flex::row()
///         .child(Icon::new(Glyph::Warning))
///         .child(Label::new("HIGH"))))
/// ```
pub struct Select {
    base: Base,
    /// Which option is chosen — its `value` — and the options it is one of.
    options: crate::widgets::options::Options,
    group: std::rc::Rc<crate::widgets::options::OptionGroup>,
    /// Whether the dropdown is open — what the list's layer follows.
    open: crate::builders::Controlled<bool>,
    /// The cursor row while open (keyboard/hover) — each option draws the cursor while it is on
    /// it.
    highlight: Signal<Option<crate::widgets::options::OptionId>>,
    cursor: heca_reactive::Memo<Option<(usize, u64)>>,
    /// Whether the keyboard moved the cursor last — only then does the list scroll to it (what the
    /// pointer is on is already in view).
    by_keyboard: Signal<bool>,
    /// Measured through the last visible choice, capped by the available window space.
    list_height: Signal<crate::style::Length>,
    /// **Where the trigger is on screen**, handed to the list's layer once layout is final, so
    /// the list hangs from it — below, flipped above when there is no room — wherever the control
    /// was scrolled to.
    trigger: Signal<heca_core::layout::Rectangle>,
    /// One path per Choice in Options::gather order, including wrappers with no box of their own.
    rows: Vec<Vec<usize>>,
}

impl Select {
    /// The open list — a [`ScrollRegion`](crate::widgets::ScrollRegion) holding the options as a
    /// column the engine lays out — found by name.
    fn list(&self) -> Option<&dyn Component> {
        self.base.input_panel()
    }

    fn list_mut(&mut self) -> Option<&mut crate::WidgetModel> {
        crate::component::area_slot(&mut self.base, LIST_AREA)
    }

    /// Whether the list is open.
    fn is_open(&self) -> bool {
        self.open.current()
    }

    fn choice(&self, index: usize) -> Option<&dyn crate::Component> {
        let list = self.list()?;
        crate::node_at(list, self.rows.get(index)?)
    }

    fn count(&self) -> usize {
        self.options.len()
    }
}

impl Select {
    /// The cursor follows the selected value until moved, then the highlighted
    /// value across insertions and reordering. A removed choice releases it.
    fn cursor(&self) -> Option<usize> {
        self.cursor.get_untracked().map(|(index, _)| index)
    }

    /// The trigger's inset from its right edge to the chevron, at its own size.
    fn pad_h(&self) -> f64 {
        f64::from(
            self.base
                .resolve(Space::Theme(crate::measure!(widgets.select.padding_x))),
        )
    }
    /// **The trigger's value slot** — where the chosen option's content is drawn: a part of the
    /// control, laid out one line tall and stopping short of the chevron.
    fn value_slot(&self) -> Rectangle {
        self.base
            .part(VALUE_AREA)
            .map_or(self.base.bounds, |slot| slot.base().bounds)
    }

    fn awaiting_choices(&self) -> bool {
        self.options.is_pending()
    }

    /// Open the list. Picks a direction (below the trigger, or flipped above when there's no room)
    /// and caps the visible rows to what fits in the viewport; longer lists scroll inside the
    /// panel.
    fn open_list(&mut self) {
        if self.count() == 0 && !self.awaiting_choices() {
            return;
        }
        self.open.user_changed(true);
        if !self.is_open() {
            return;
        }
        // The open reaction handles focus and cursor state for both user and caller openings.
        self.size_list();
        self.base.mark_needs_layout();
    }

    fn reset_cursor(&self) {
        self.highlight.set(None);
        // Opening shows the chosen row: the list scrolls to it as a keyboard move would.
        self.by_keyboard.set(true);
    }

    /// Close the list: it is hidden, keeping its place in the flow (the control's width is its).
    fn close(&mut self) {
        self.open.user_changed(false);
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

    /// Whether the pointer is over the open list at all — a row, or the list's own scrollbar.
    fn over_list(&self) -> bool {
        self.list().is_some_and(|list| list.base().hovered())
    }
}

#[crate::lifecycle]
impl Select {
    fn on_mount(&self) {
        crate::component::reaction::follow_before_measure(
            self,
            |select| {
                let open = select.open.signal();
                move || open.get()
            },
            |select, open| {
                // A rebind of the same open list is not a new opening.
                if !open {
                    select.reset_cursor();
                } else if select.base.usable() && !select.base.is_focused() {
                    select.base.focus(false);
                }
            },
        );
    }
}

#[crate::widget]
impl Component for Select {
    crate::builders::retain_value!(options, open; highlight, by_keyboard);

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn on_layout(&mut self) {
        self.gather_options();
        if self.is_open() {
            if self.rows.is_empty() {
                self.open.settle_local(false);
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

    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if self.base.disabled.get_untracked() {
            return Handled::No;
        }
        if matches!(
            ev,
            Event::PointerDown(_)
                | Event::Widget(
                    WidgetIntent::MenuUp | WidgetIntent::MenuDown | WidgetIntent::Activate
                )
                | Event::Key {
                    key: GridKey::Enter | GridKey::Space | GridKey::ArrowDown,
                    pressed: true
                }
        ) {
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
            Event::PointerDown(p) if p.button == crate::PointerButton::Left => {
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

    #[test]
    fn moving_to_the_last_option_resolves_one_cursor_for_the_whole_group() {
        let mut select = Select::from((0..32).map(|i| i.to_string())).open(true);
        crate::LayoutEngine::new().compute(&mut select, crate::Size::new(500., 300.));
        let last = select.count() - 1;
        select.options.cursor_resolutions.set(0);
        select.highlight.set(select.options.option_at(last));
        let cursor = select.group.cursor.as_ref().unwrap();
        for index in 0..=last {
            let node = select.choice(index).unwrap().base().focus_id();
            assert_eq!(cursor(node), index == last);
        }
        assert_eq!(select.options.cursor_resolutions.get(), 1);
    }

    #[test]
    fn a_retained_select_only_reacts_to_open_while_mounted() {
        let open = heca_reactive::signal(false);
        let mut select = Select::from(["one", "two"]).open(open);
        let mut layout = crate::LayoutEngine::new();
        let size = Size::new(500., 300.);
        layout.compute(&mut select, size);
        crate::component::lifecycle::unmount_tree(&mut select);
        open.set(true);
        crate::component::reaction::run_due(&mut select);
        assert!(!select.base.is_focused());
        layout.compute(&mut select, size);
        assert!(select.base.is_focused());
    }
}
