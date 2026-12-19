//! Motion for ScrollRegion.

use super::*;

impl ScrollRegion {
    /// **Whether it scrolls across at all** — its horizontal overflow is `Hidden` (code moves it)
    /// or `Scroll` (the user does too).
    pub(super) fn scrolls_x(&self) -> bool {
        self.base.style.layout.overflow_x.keeps_content_size()
    }
    /// Whether it scrolls down at all — see [`scrolls_x`](Self::scrolls_x).
    pub(super) fn scrolls_y(&self) -> bool {
        self.base.style.layout.overflow_y.keeps_content_size()
    }
    /// **Whether the user scrolls it across** — the wheel, a scrollbar, the scroll keys: `Scroll`.
    pub(super) fn user_scrolls_x(&self) -> bool {
        self.base.style.layout.overflow_x.scrolled_by_user()
    }
    /// Whether the user scrolls it down — see [`user_scrolls_x`](Self::user_scrolls_x).
    pub(super) fn user_scrolls_y(&self) -> bool {
        self.base.style.layout.overflow_y.scrolled_by_user()
    }
    /// Where the content **wants** to sit: the scroll offset, less the centring pad.
    ///
    /// The pad rides the same shift as the offset, and subtracts: a positive pad moves the content
    /// **down and right**, into the middle of the room it does not fill. The two never fight —
    /// where there is slack the offset is pinned at 0, and where there is none the pad is.
    pub(super) fn desired_shift(&self) -> (f64, f64) {
        let (pad_x, pad_y) = self.center_pad();
        let (anchor_x, anchor_y) = self.anchored_shift();
        (
            anchor_x.unwrap_or(self.scroll_offset_x.get_untracked() as f64 - pad_x),
            anchor_y.unwrap_or(self.scroll_offset.get_untracked() as f64 - pad_y),
        )
    }
    /// **The shift that puts the anchored share of the content at the middle of the viewport**, on
    /// each axis that scrolls — `None` on an axis it does not move, or with no anchor. The share is
    /// of how far the content reaches from the region's top-left
    /// ([`raw_extent`](Self::raw_extent)).
    fn anchored_shift(&self) -> (Option<f64>, Option<f64>) {
        let Some(share) = self.anchor.as_ref().map(|a| f64::from(a.now_untracked())) else {
            return (None, None);
        };
        let (reach_w, reach_h) = self.raw_extent();
        let vp = self.base.bounds.size;
        let at = |reach: f64, viewport: f64| share * reach - viewport / 2.0;
        (
            self.scrolls_x().then(|| at(reach_w, vp.w)),
            self.scrolls_y().then(|| at(reach_h, vp.h)),
        )
    }
    /// Clamp a shift so the content can **never leave the viewport**.
    ///
    /// The position of an overscrolling surface is two numbers added together — the centring pad
    /// and the scroll offset — and bounding each of them separately does not bound their sum. Twice
    /// now that sum has carried the whole map off screen, leaving an empty window and no way back
    /// but the keyboard. This is the invariant that cannot be violated by any combination of them:
    /// a quarter of the viewport's worth of content stays on screen, whatever the two parts say.
    pub(super) fn clamp_visible(&self, shift: (f64, f64)) -> (f64, f64) {
        let vp = self.base.bounds.size;
        let (content_w, content_h) = self.raw_extent();
        let clamp = |s: f64, viewport: f64, content: f64| {
            if viewport <= 0.0 || content <= 0.0 {
                return s;
            }
            let keep = (viewport * f64::from(metrics().scroll_region.keep_in_view)).min(content);
            s.clamp(keep - viewport, content - keep)
        };
        (
            clamp(shift.0, vp.w, content_w),
            clamp(shift.1, vp.h, content_h),
        )
    }
    /// **Aim the content at where it wants to sit** — the one writer of [`aim`](Self::aim). A
    /// region that does not glide, and the first aim of one that does, land there now.
    pub(super) fn aim(&mut self) {
        let (x, y) = self.clamp_visible(self.desired_shift());
        let to = Point::new(x, y);
        if to == self.aim.get_untracked() && self.landed {
            return;
        }
        self.aim.set(to);
        if !self.glides || !self.landed {
            self.landed = true;
            self.shift.snap();
        }
    }
    /// **Put the shift on the children**: aim, then move the content by what changed since the
    /// shift baked in last. Idempotent when in step; run before anything reads the bounds (an
    /// event, a layout) and whenever the glide moves.
    pub(super) fn sync_shift(&mut self) {
        self.aim();
        let at = self.shift.get_untracked();
        let (target_x, target_y) = (at.x, at.y);
        // **Scrolling is an offset on content the engine already laid out, as in CSS** — the
        // content keeps its size and order, only where it is drawn changes. It stays a shift of the
        // children rather than a layout input, because a layout pass per wheel tick would re-run
        // the engine over the whole content to move it by a few pixels.
        let dy = self.applied_offset - target_y;
        let dx = self.applied_offset_x - target_x;
        if dx != 0.0 || dy != 0.0 {
            // Every child that is not placed, hidden ones too, so the content moves as one. No test
            // can tell a hidden one apart: showing it asks for a layout, which shifts everything
            // again from the natural positions.
            let content = self
                .base
                .children
                .iter_mut()
                .filter(|child| super::geometry::is_content(child.as_ref()));
            heca_reactive::batch(|| {
                for child in content {
                    shift_subtree(child.as_mut(), dx, dy);
                }
            });
            self.applied_offset = target_y;
            self.applied_offset_x = target_x;
            self.base.mark_needs_paint();
        }
    }
}
