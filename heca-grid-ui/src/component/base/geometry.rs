//! Measured boxes, their published values and clipping.

use super::*;

/// A scrolling viewport knows the height of its rows by estimate or by their actual boxes.
/// The count is an input. Its last measured extent is only a layout constraint.
pub(super) struct RowLimit {
    count: crate::builders::LiveValue<usize>,
    height: Option<f32>,
}

#[derive(PartialEq)]
struct VisibleRows;

impl Base {
    pub(in crate::component) const UNKNOWN_VIEWPORT: Size = Size::new(f64::MAX, f64::MAX);

    fn known_viewport(size: Size) -> Option<Size> {
        (size.w.is_finite() && size.h.is_finite() && size.w < f64::MAX && size.h < f64::MAX)
            .then_some(size)
    }

    /// The window of this tree. Another tree may have been laid out on the same thread since.
    pub(crate) fn layout_viewport(&self) -> Option<Size> {
        Self::known_viewport(self.viewport)
    }

    pub(crate) fn paint_viewport(&self, cx: &PaintCx) -> Option<Size> {
        Self::known_viewport(cx.viewport()).or_else(|| self.layout_viewport())
    }

    pub(crate) fn limit_rows(&mut self, count: crate::builders::LiveValue<usize>) {
        if count.changes() {
            let read = count.clone();
            self.relayout_on_as(VisibleRows, move || {
                read.now();
            });
        } else {
            self.unfollow(&VisibleRows);
        }
        self.row_limit = Some(Box::new(RowLimit {
            count,
            height: None,
        }));
    }

    pub(crate) fn visible_rows(&self) -> Option<usize> {
        self.row_limit
            .as_ref()
            .map(|limit| limit.count.now_untracked())
    }

    /// Settle before paint, including when only the limit changed or the last row disappeared.
    pub(crate) fn measure_rows(&mut self, height: Option<f32>) {
        if let Some(limit) = &mut self.row_limit
            && limit.height != height
        {
            limit.height = height;
            self.mark_needs_layout();
        }
    }

    /// Cap a measured row window at its rows. Returns whether it keeps its measured height
    /// instead of taking a part of its column.
    pub(crate) fn constrain_rows(&self, style: &mut taffy::Style, vertical_flex: bool) -> bool {
        use taffy::{Dimension, ExpandedDimension, ExpandedLengthPercentageAuto as Bound};
        let Some(height) = self.row_limit.as_ref().and_then(|limit| limit.height) else {
            return false;
        };
        // Combine like units. Only the parent can resolve a percentage, so keep it
        // on one axis of the constraint and the measured pixels on the other.
        let cap = match style.max_size.height.expand() {
            Bound::Length(max) => max.min(height),
            Bound::Percent(max) => match style.size.height.expand() {
                ExpandedDimension::Percent(share) => {
                    style.size.height = Dimension::percent(share.min(max));
                    height
                }
                size => {
                    let preferred = match size {
                        ExpandedDimension::Length(px) => px.min(height),
                        _ => height,
                    };
                    style.size.height = Dimension::length(preferred);
                    // A zero flex basis would discard the measured height. Leave the
                    // percentage maximum to the parent and allow this row to shrink.
                    if vertical_flex {
                        style.flex_basis = Dimension::auto();
                        style.flex_grow = 0.0;
                    }
                    return vertical_flex;
                }
            },
            _ => height,
        };
        style.max_size.height = taffy::LengthPercentageAuto::length(cap);
        false
    }
}

impl Base {
    /// Projected children keep the membership of the layout container that received them.
    pub(crate) fn layout_parent_for_children(&self, parent: Option<u64>) -> Option<u64> {
        if self.projects_children() {
            parent
        } else {
            Some(self.focus_id())
        }
    }

    /// Effective height private measurement uses while the authored style stays intact.
    pub(crate) fn measurement_height(&self) -> crate::Length {
        if self.parent_fills_height {
            crate::Length::FULL
        } else {
            self.style.layout.height
        }
    }

    pub(crate) fn observe_window_box(
        &mut self,
        shown: bool,
    ) -> heca_reactive::ReadSignal<Option<Rectangle>> {
        if self.observed_box.get().is_none() {
            // Opening, hiding and the end of an animated exit change eligibility without
            // necessarily moving the box. Publish them on placement, not by polling in tick().
            self.relayout_on(self.visible);
            self.relayout_on(self.open);
        }
        self.observed_box
            .get_or_init(|| self.published(shown.then_some(self.bounds)))
            .read_only()
    }

    /// **Its box, relative to its parent's box, before scroll and placement shifts** — CSS's
    /// `offsetLeft` / `offsetTop` / `offsetWidth` / `offsetHeight`, read now. The layout pass
    /// writes it before this widget's `on_layout`, so it is current there, in paint and in an
    /// event; scrolling or an arrival moves what is painted, never this.
    ///
    /// **Which to use where:** read in `on_layout`, paint or an event — `offset_box()`; follow from
    /// a builder or a memo — [`offset_box_signal`](Self::offset_box_signal).
    ///
    /// ```ignore
    /// fn on_layout(&mut self) {
    ///     let header = self.header.base().offset_box();
    ///     self.body_top = header.loc.y + header.size.h;
    /// }
    /// ```
    pub fn offset_box(&self) -> Rectangle {
        self.offset_box
    }

    /// **How far its content reaches, from its top-left** — CSS's `scrollWidth` / `scrollHeight`,
    /// read now: the farthest edge of the children it lays out, never less than its own size. A
    /// placed child (out of the flow) and a hidden one are not part of it. Written by the layout
    /// pass with `offset_box`, and like it, before scroll shifts.
    ///
    /// **Which to use where:** read in `on_layout`, paint or an event — `scroll_size()`; follow
    /// from a builder or a memo — [`scroll_size_signal`](Self::scroll_size_signal).
    ///
    /// ```ignore
    /// fn on_layout(&mut self) {
    ///     let bottom = self.base().scroll_size().h - self.base().bounds.size.h;
    /// }
    /// ```
    pub fn scroll_size(&self) -> Size {
        self.content_size.at_least(self.offset_box.size)
    }

    /// **How far its content reaches, from its top-left, NOT floored at its own size** — what
    /// centring reads: content smaller than the box shows here as smaller, where
    /// [`scroll_size`](Self::scroll_size) reports the box. The same children count: the ones it
    /// lays out, not a placed or a hidden one. Written by the layout pass with
    /// `offset_box`, before scroll shifts.
    ///
    /// **Which to use where:** read in `on_layout`, paint or an event — `content_size()`; follow
    /// from a builder or a memo — [`content_size_signal`](Self::content_size_signal).
    ///
    /// ```ignore
    /// fn on_layout(&mut self) {
    ///     let slack = self.base().bounds.size.h - self.base().content_size().h;
    /// }
    /// ```
    pub fn content_size(&self) -> Size {
        self.content_size
    }

    /// **`offset_box` as a value to follow** — what a builder or a memo reads.
    /// The layout pass publishes it once per pass, only when it changed, and all together, so a
    /// follower runs after every box in the tree is final and sees no box new beside one old; a
    /// scroll wakes nobody.
    ///
    /// **Which to use where:** follow from a builder or a memo — `offset_box_signal()`; read in
    /// `on_layout`, paint or an event — `offset_box`.
    ///
    /// Asked for before it was published, it asks for one more layout pass, which publishes it.
    ///
    /// ```ignore
    /// // an underline that follows the selected tab, read from the tab itself
    /// let tab = selected_tab.base().offset_box_signal();
    /// underline.left(move || tab.get().loc.x).width(move || tab.get().size.w)
    /// ```
    pub fn offset_box_signal(&self) -> heca_reactive::ReadSignal<Rectangle> {
        self.offset_box_signal
            .get_or_init(|| self.published(self.offset_box))
            .read_only()
    }

    /// **[`scroll_size`](Self::scroll_size) as a value to follow** — published with
    /// [`offset_box_signal`](Self::offset_box_signal), in the same batch.
    ///
    /// **Which to use where:** follow from a builder or a memo — `scroll_size_signal()`; read in
    /// `on_layout`, paint or an event — [`scroll_size`](Self::scroll_size).
    ///
    /// ```ignore
    /// let reach = region.base().scroll_size_signal();
    /// let can_scroll = move || reach.get().h > region_height.get();
    /// ```
    pub fn scroll_size_signal(&self) -> heca_reactive::ReadSignal<Size> {
        self.scroll_size_signal
            .get_or_init(|| self.published(self.scroll_size()))
            .read_only()
    }

    /// **`content_size` as a value to follow** — published with
    /// [`offset_box_signal`](Self::offset_box_signal), in the same batch.
    ///
    /// **Which to use where:** follow from a builder or a memo — `content_size_signal()`; read in
    /// `on_layout`, paint or an event — `content_size`.
    ///
    /// ```ignore
    /// let content = region.base().content_size_signal();
    /// let fits = move || content.get().h <= region_height.get();
    /// ```
    pub fn content_size_signal(&self) -> heca_reactive::ReadSignal<Size> {
        self.content_size_signal
            .get_or_init(|| self.published(self.content_size))
            .read_only()
    }

    /// A value the layout pass will publish, made in this widget's scope — and one more pass
    /// asked for, so it is published before anything is drawn from it.
    fn published<T: 'static>(&self, before: T) -> heca_reactive::Signal<T> {
        self.mark_needs_layout();
        heca_reactive::with_scope(self.scope, || heca_reactive::signal(before))
    }

    /// The published box, if anything asked for it — the layout pass's half.
    pub(crate) fn published_box(&self) -> Option<heca_reactive::Signal<Rectangle>> {
        self.offset_box_signal.get().copied()
    }

    /// The published content reach, if anything asked for it — the layout pass's half.
    pub(crate) fn published_scroll_size(&self) -> Option<heca_reactive::Signal<Size>> {
        self.scroll_size_signal.get().copied()
    }

    /// The published content size, if anything asked for it — the layout pass's half.
    pub(crate) fn published_content_size(&self) -> Option<heca_reactive::Signal<Size>> {
        self.content_size_signal.get().copied()
    }

    /// **Where this widget's content goes** — [`bounds`](crate::component::BaseFields::bounds) less
    /// its own border and padding on each side, the CSS content box. A widget that draws its own
    /// content (a label's text) draws it here: drawing into the whole box put a padded label's text
    /// against its left edge, so a letter given room on both sides sat to one side of it.
    pub fn content_rect(&self) -> Rectangle {
        let b = self.bounds;
        let l = &self.style.layout;
        let font = self.font;
        let border = f64::from(self.border_width(&crate::layout::laid_out().1));
        let (right, bottom) = self.trailing_padding();
        let left = f64::from(l.pad_left(font)) + border;
        let top = f64::from(l.pad_top(font)) + border;
        let right = f64::from(right) + border;
        let bottom = f64::from(bottom) + border;
        Rectangle::new(
            Point::new(b.loc.x + left, b.loc.y + top),
            Size::new(
                (b.size.w - left - right).max(0.0),
                (b.size.h - top - bottom).max(0.0),
            ),
        )
    }

    pub fn highlight_rect(&self, inset: f64) -> Rectangle {
        let b = self.bounds;
        let l = &self.style.layout;
        let font = self.font;
        let (left, right) = (
            inset.min(l.pad_left(font) as f64),
            inset.min(l.pad_right(font) as f64),
        );
        let (top, bottom) = (
            inset.min(l.pad_top(font) as f64),
            inset.min(l.pad_bottom(font) as f64),
        );
        Rectangle::new(
            Point::new(b.loc.x + left, b.loc.y + top),
            Size::new(
                (b.size.w - left - right).max(0.0),
                (b.size.h - top - bottom).max(0.0),
            ),
        )
    }

    /// **Whether this widget cuts what it holds to its box** — its
    /// [`Overflow`](crate::Overflow) is `Clip` or `Scroll`.
    ///
    /// Without it, content scrolled out of a [`ScrollRegion`](crate::widgets::ScrollRegion) stays
    /// clickable where it *would* have been: its bounds are real, it simply isn't drawn. **Three
    /// walks ask it**, and each one that forgets shows the same defect from a different angle:
    /// paint (the clip itself), input ([`hit_test`](crate::pointer::hit_test) — a row past the fold
    /// is not clickable) and the **picker** ([`hint`](crate::hint) — a row past the fold gets no
    /// letter, and its keycap is not drawn over the bars). A fourth walk over the tree asks it too.
    pub fn cuts_children(&self) -> bool {
        self.style.layout.cuts()
    }

    /// **`cut` opened on each axis this widget does not cut** — that axis takes `outer`'s extent,
    /// or the whole plane when nothing outside cuts. The one answer to "where is what it holds
    /// cut", asked by paint (with the clip in force), the pointer and the picker, so an axis left
    /// open is open for all three.
    pub fn cut_open_where_uncut(&self, cut: Rectangle, outer: Option<Rectangle>) -> Rectangle {
        let outer = outer.unwrap_or_else(crate::component::plane);
        let layout = &self.style.layout;
        let (x, w) = match layout.overflow_x.cuts() {
            true => (cut.loc.x, cut.size.w),
            false => (outer.loc.x, outer.size.w),
        };
        let (y, h) = match layout.overflow_y.cuts() {
            true => (cut.loc.y, cut.size.h),
            false => (outer.loc.y, outer.size.h),
        };
        Rectangle::new(
            heca_core::layout::Point::new(x, y),
            heca_core::layout::Size::new(w, h),
        )
    }

    /// **The one widget a widget with no box of its own stands for**, for the picker, paint and
    /// input — when it holds exactly one. A list has independent members even when only one is
    /// currently materialized.
    pub(crate) fn wrapped(&self) -> Option<&dyn Component> {
        if self.is_contents()
            && self.bound.is_empty()
            && let [child] = &self.children[..]
        {
            Some(child.as_ref())
        } else {
            None
        }
    }

    /// A view rendering a fixed layer is itself positioned on the window.
    pub(crate) fn is_fixed(&self) -> bool {
        self.style.layout.fixed || self.wrapped().is_some_and(|child| child.base().is_fixed())
    }

    /// Reset before resolving either overflow axis, including in the paint walk
    /// where the child clip is prepared before the overlay band is entered.
    pub(crate) fn layer_clip(&self, outer: Option<Rectangle>) -> Option<Rectangle> {
        if self.is_fixed() {
            self.node.map(|_| Rectangle::from_size(self.viewport))
        } else {
            outer
        }
    }

    /// A fixed layer begins at the window, outside its declaring container's clip.
    /// Descendants narrow that clip normally, including on a single overflow axis.
    pub(crate) fn child_clip(
        &self,
        outer: Option<Rectangle>,
        bounds: Option<Rectangle>,
    ) -> Option<Rectangle> {
        let outer = self.layer_clip(outer);
        let Some(bounds) = bounds else { return outer };
        let cut = self.cut_open_where_uncut(bounds, outer);
        Some(outer.map_or(cut, |clip| {
            clip.intersection(cut)
                .unwrap_or(Rectangle::new(cut.loc, Size::default()))
        }))
    }
}
