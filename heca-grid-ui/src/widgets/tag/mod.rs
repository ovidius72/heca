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

use crate::builders::{LayoutExt, PlaceExt, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Justify};
use crate::widgets::Label;
use heca_core::layout::{Point, Rectangle, Size};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// The first segment, found by name — the one [`Tag::leading`] puts its slot in.
const FIRST_SEGMENT_AREA: &str = "first";
/// The first segment's leading slot, by the name a caller fills it with.
const LEADING: &str = "leading";

/// A small labeled chip of one or more segments.
pub struct Tag {
    base: Base,
    /// Pill hue for the fill, border and dividers (default: theme muted).
    color: Option<Color>,
}

mod segment;
pub use segment::TagSegment;

#[heca_grid_ui_macros::props]
impl Tag {
    /// A new chip whose first segment shows `label`. Add a leading icon with
    /// [`leading`](Tag::leading), or further segments with [`segment`](Tag::segment).
    /// The text is fixed or one that changes — the values
    /// [`Label::new`](crate::widgets::Label::new) takes.
    pub fn new(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::of(TagSegment::new(Label::new(label)))
    }

    /// A chip whose first segment is `first` — a configured label (a path cut at its start, a
    /// tone), what leads it, whether it may give up width.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn of(first: TagSegment) -> Self {
        let base = Base::new()
            .outline(Outline::of(Edge::Theme))
            // A chip: the surfaces' corner, held to half its height.
            .radius(heca_theme::RadiusToken::theme(crate::measure!(
                border_radius
            )))
            .child(crate::WidgetModel::new(first.area(FIRST_SEGMENT_AREA)))
            .named_content_area(LEADING, FIRST_SEGMENT_AREA);
        // What the chip holds stays inside the chip (CSS `overflow: hidden`). Its text step is the
        // chip's own, and every segment's text and icon inherit it.
        Self { base, color: None }
            .direction(Direction::Row)
            .align(Align::Center)
            .justify(Justify::Center)
            .padding_x(crate::style::Space::theme(crate::measure!(
                widgets.tag.padding_x
            )))
            .padding_y(crate::style::Space::theme(crate::measure!(
                widgets.tag.padding_y
            )))
            .gap(crate::style::Space::theme(crate::measure!(
                widgets.tag.segment_gap
            )))
            .overflow(crate::Overflow::Clip)
            .font_size(crate::style::TextToken::theme(crate::measure!(
                widgets.tag.font_size
            )))
    }

    /// Set the leading slot of the **first** segment — typically an
    /// [`Icon`](super::Icon).
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn leading(mut self, c: impl crate::builders::IntoComponent) -> Self {
        // Before the words, whatever was added before it: CSS `order: -1`.
        self.base
            .fill_content(Some(LEADING), c.into_component().order(-1));
        self
    }

    /// Append a segment — a [`TagSegment`], or any composed content. A thin divider is drawn
    /// before it.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn segment(mut self, c: impl crate::builders::IntoComponent) -> Self {
        // Each segment is cut to its own box (as the first one is), so fixed leading slots and
        // segments that do not shrink stay inside it in a very narrow chip. Fitting never changes a
        // tooltip's value.
        self.base
            .fill_content(None, c.into_component().overflow(crate::Overflow::Clip));
        self
    }

    /// Append a text segment — `segment(TagSegment::new(Label::new(label)))`.
    /// The text is fixed or one that changes — the values
    /// [`Label::new`](crate::widgets::Label::new) takes.
    #[heca_grid_ui_macros::host_only("not authorable as a single scalar property")]
    pub fn segment_text(self, label: impl crate::builders::IntoLive<String>) -> Self {
        self.segment(TagSegment::new(Label::new(label)))
    }

    /// Pill hue for the fill, border and dividers (default: the theme muted token).
    #[heca_grid_ui_macros::prop]
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
}

impl Component for Tag {
    /// **A tag's first segment is its own words**, so a text write addressed to the tag reaches the
    /// label in it — the label answers, as it answers any write. Later segments are child labels
    /// and answer for themselves.
    fn set_text(&self, text: String) -> bool {
        self.base
            .child_area(FIRST_SEGMENT_AREA)
            .is_some_and(|first| {
                first
                    .base()
                    .children
                    .iter()
                    .any(|c| c.set_text(text.clone()))
            })
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// **A segment the chip cuts off offers its whole text on hover.** A segment that shrinks has
    /// its label cut the text, and the label says so itself; one that does not shrink
    /// (`.shrink(0.0)`) is cut by the chip's edge instead, which only the tag can see.
    /// Same rule as a label's: the tooltip is there while the segment does not fit and goes when it
    /// fits, and a tooltip written by hand wins.
    fn on_layout(&mut self) {
        use crate::widgets::tooltip::Tip;
        use heca_reactive::{SignalUpdate, SignalWith};
        let chip = self.base.bounds;
        for segment in &mut self.base.children {
            let at = segment.base().bounds;
            let cut_off = at.loc.x + at.size.w > chip.loc.x + chip.size.w + 0.5
                || at.loc.x < chip.loc.x - 0.5;
            match &segment.base().tooltip {
                Some(tip) if !tip.is_clipped_segment() => continue,
                _ if !cut_off => segment.base_mut().tooltip = None,
                tip => {
                    let text = segment.text_summary().unwrap_or_default();
                    if let Some(tip) = tip {
                        if tip.text.with_untracked(|old| *old != text) {
                            tip.text.set(text);
                        }
                    } else {
                        segment.base_mut().tooltip = Some(Tip::clipped_segment(text));
                    }
                }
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

impl StyleExt for Tag {}
