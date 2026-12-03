//! [`Tag`] — a small **chip**: one or more segments (each an optional leading
//! [`Icon`](super::Icon) + a label) in a rounded, subtly-bordered pill, with a
//! thin divider between segments.
//!
//! Where [`Badge`](super::Badge) is a solid status token (`RUN`, `M`, `OFFLINE`),
//! `Tag` is the quieter metadata chip that can **carry an icon** and **multiple
//! sections** — e.g. a status-bar segment `⎇ main │ 5 • +152 -12`. It is a
//! display widget: it lays out its segments and paints the pill chrome (radius,
//! border width and colors all from the [`Theme`](crate::theme::Theme) — nothing
//! hardcoded); the slots draw themselves, so it stays composable and neutral.

use crate::builders::{LayoutExt, Parent, PlaceExt, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Justify};
use crate::widgets::Label;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// The first segment, found by name — the one [`Tag::leading`] puts its slot in.
const FIRST_SEGMENT_AREA: &str = "first";

/// A small labeled chip of one or more segments.
pub struct Tag {
    base: Base,
    /// Pill hue for the fill, border and dividers (default: theme muted).
    color: Option<Color>,
    label: Signal<String>,
}

mod segment;
use segment::segment;

#[heca_grid_ui_macros::props]
impl Tag {
    /// A new chip whose first segment shows `label`. Add a leading icon with
    /// [`leading`](Tag::leading), or further segments with [`segment`](Tag::segment).
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    pub fn new(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from_label(Label::new(label))
    }

    /// A first segment with a configured label (for example, path truncation or a semantic tone).
    #[heca_grid_ui_macros::host_only("composed label content")]
    pub fn from_label(label: Label) -> Self {
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme))
            // A chip: the surfaces' corner, held to half its height.
            .radius(heca_theme::RadiusToken::theme(crate::measure!(
                border_radius
            )));
        base.style.layout.direction = Direction::Row;
        base.style.layout.align = Align::Center;
        base.style.layout.justify = Justify::Center;
        base.style.layout.padding_x = Some(crate::style::Space::theme(crate::measure!(
            widgets.tag.padding_x
        )));
        base.style.layout.padding_y = Some(crate::style::Space::theme(crate::measure!(
            widgets.tag.padding_y
        )));
        base.style.layout.gap =
            crate::style::Space::theme(crate::measure!(widgets.tag.segment_gap));
        let label_signal = label.text_signal();
        // A segment cut by a narrow chip offers its whole text on hover: its label does that.
        let base = base.child(crate::WidgetModel::new(
            segment()
                .child(label)
                .area(FIRST_SEGMENT_AREA)
                .overflow(crate::Overflow::Clip),
        ));
        // What the chip holds stays inside the chip (CSS `overflow: hidden`). Its text step is the
        // chip's own, and every segment's text and icon inherit it.
        Self {
            base,
            color: None,
            label: label_signal,
        }
        .overflow(crate::Overflow::Clip)
        .font_size(crate::style::TextToken::theme(crate::measure!(
            widgets.tag.font_size
        )))
    }

    /// Set the leading slot of the **first** segment — typically an
    /// [`Icon`](super::Icon).
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn leading(mut self, c: impl crate::builders::IntoComponent) -> Self {
        if let Some(first) = self.base.child_in_area(FIRST_SEGMENT_AREA) {
            first.base_mut().children.insert(0, c.into_component());
        }
        self
    }

    /// Append a segment (its own composed content, e.g. a row of `Icon`/`Label`).
    /// A thin divider is drawn before it.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn segment(mut self, c: impl crate::builders::IntoComponent) -> Self {
        // Each segment is cut to its own box (as the first one is), so fixed leading slots and
        // segments that do not shrink stay inside it in a very narrow chip. Fitting never changes a
        // tooltip's value.
        self.base
            .children
            .push(c.into_component().overflow(crate::Overflow::Clip));
        self
    }

    /// Whether the most recently added segment may give up width. Short identifiers can
    /// keep their natural width while path or description segments absorb the squeeze.
    #[heca_grid_ui_macros::prop]
    pub fn segment_shrink(mut self, shrink: bool) -> Self {
        // The segment this builder follows — the one just added — given its share as any child is.
        if let Some(segment) = self.base.children.pop() {
            let share = if shrink { 1.0 } else { 0.0 };
            self.base.children.push(segment.shrink(share));
        }
        self
    }

    /// Append a component **inside** the segment at `idx` (no new segment, no divider), so it sits
    /// right next to that segment's existing content — e.g. a small dimmed suffix after a label.
    /// Out-of-range `idx` is a no-op.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn append_to_segment(mut self, idx: usize, c: impl crate::builders::IntoComponent) -> Self {
        // syntax-ok: segments are a list, and this API names one by its place
        if let Some(seg) = self.base.children.get_mut(idx) {
            seg.base_mut().children.push(c.into_component());
        }
        self
    }

    /// Append a text segment. Use [`segment_label_with`](Self::segment_label_with) to
    /// compose leading content beside a configured label.
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    #[heca_grid_ui_macros::host_only("not authorable as a single scalar property")]
    pub fn segment_text(self, label: impl crate::builders::IntoLive<String>) -> Self {
        self.segment_text_keyed(label, None)
    }

    /// The same, **naming the words** so a host can change them later without rebuilding the tag
    /// (`set_text_by_key`). A pane header does this: the program it shows changes twice per
    /// command, and rebuilding for it blinks the whole bar out.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn segment_text_keyed(
        self,
        label: impl crate::builders::IntoLive<String>,
        key: Option<&str>,
    ) -> Self {
        use crate::builders::IdentityExt as _;
        let mut text = Label::new(label);
        if let Some(k) = key {
            text = text.key(k);
        }
        self.segment_label(text)
    }

    /// Append a configured label. The segment's tooltip follows
    /// the label's full value, even when its visible text is shortened or updated in place.
    #[heca_grid_ui_macros::host_only("composed label content")]
    pub fn segment_label(self, label: Label) -> Self {
        self.label_segment(label, None)
    }

    /// Append a configured label and ordinary leading content, with automatic conversion.
    #[heca_grid_ui_macros::host_only("composed label and leading content")]
    pub fn segment_label_with(
        self,
        label: Label,
        leading: impl crate::builders::IntoComponent,
    ) -> Self {
        self.label_segment(label, Some(leading.into_component()))
    }

    /// Pill hue for the fill, border and dividers (default: the theme muted token).
    #[heca_grid_ui_macros::prop]
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    /// **What the first segment says** — a fixed text or one that changes (a `Signal<String>`, a
    /// `Memo<String>`, a function reading signals), followed in place.
    ///
    /// ```ignore
    /// Tag::new("").label(move || format!("{}/{}", at.get(), total.get()))
    /// ```
    ///
    /// HTML `<label>`.
    #[heca_grid_ui_macros::prop]
    pub fn label(mut self, label: impl crate::builders::IntoLive<String>) -> Self {
        label.into_live().layout_in(self.label, &mut self.base);
        self
    }

    /// The reactive signal for the first segment's text label.
    pub fn label_signal(&self) -> Signal<String> {
        self.label
    }
}

impl Tag {
    fn label_segment(self, label: Label, leading: Option<crate::WidgetModel>) -> Self {
        let mut seg = segment().child(label);
        if let Some(icon) = leading {
            seg.base_mut().children.insert(0, icon);
        }
        self.segment(seg)
    }
}

impl Component for Tag {
    /// **A tag's first segment is its own words**, so it answers a text write in place — the same
    /// as a `Label`. Later segments are child labels and answer for themselves.
    fn set_text(&self, text: String) -> bool {
        use heca_reactive::SignalUpdate as _;
        self.label.set(text);
        true
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The tag renders its own text (it composes no `Label`), so it supplies its
    /// [accessible name](Component::text_summary) itself.
    fn text_summary(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }

    /// **A segment the chip cuts off offers its whole text on hover.** A segment that shrinks has
    /// its label cut the text, and the label says so itself; one that does not shrink
    /// (`segment_shrink(false)`) is cut by the chip's edge instead, which only the tag can see. Same
    /// rule as a label's: the tooltip is there while the segment does not fit and goes when it
    /// fits, and a tooltip written by hand wins.
    fn on_layout(&mut self) {
        use crate::widgets::tooltip::Tip;
        let chip = self.base.bounds;
        for segment in &mut self.base.children {
            let at = segment.base().bounds;
            let cut_off = at.loc.x + at.size.w > chip.loc.x + chip.size.w + 0.5
                || at.loc.x < chip.loc.x - 0.5;
            let automatic = segment.base().tooltip.as_ref().map(Tip::is_automatic);
            match (automatic, cut_off) {
                (None, true) => {
                    let text = segment.text_summary().unwrap_or_default();
                    segment.base_mut().tooltip = Some(Tip::cut_text(heca_reactive::signal(text)));
                }
                (Some(true), false) => segment.base_mut().tooltip = None,
                _ => {}
            }
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        let (muted, border_w, ia) = {
            let t = cx.theme();
            (
                t.colors.muted,
                cx.edge_width(&self.base, Edge::Theme),
                t.colors.interaction,
            )
        };
        let c = self.color.unwrap_or(muted);
        let pill = self.base.bounds;
        // Radius from the theme (rounder than a box), clamped to a capsule.
        let radius = self.base.corner(cx.theme());
        // Theme rest glow (`PaintCx::rest_glow`), toned to the tag color, so the
        // pill honors the `glow_size` setting at rest like every surface.
        let glow = cx
            .rest_glow(metrics().tag.glow_radius.resolve(self.base.font) * metrics().tag.glow)
            .map(|g| Glow { color: c, ..g });
        cx.rect(
            pill,
            c.with_alpha(ia.tag_fill),
            cx.edge(&self.base, Edge::Theme, c.with_alpha(ia.tag_border)),
            radius,
            glow,
        );

        // The dividers stay inside the chip, as its segments do.
        cx.with_clip(pill, |cx| {
            // Thin dividers in the gap between consecutive segments.
            let divider = c.with_alpha(ia.tag_border);
            let inset = pill.size.h * metrics().tag.divider_inset_frac;
            for pair in self.base.children.windows(2) {
                let (prev, cur) = (pair[0].base().bounds, pair[1].base().bounds);
                let x = (prev.loc.x + prev.size.w + cur.loc.x) / 2.0;
                cx.rect(
                    Rectangle::new(
                        Point::new(x, pill.loc.y + inset),
                        Size::new(f64::from(border_w), pill.size.h - 2.0 * inset),
                    ),
                    divider,
                    None,
                    0.0,
                    None,
                );
            }
        });
    }
}

impl LayoutExt for Tag {}
impl StyleExt for Tag {}
