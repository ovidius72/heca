//! Geometry for ScrollRegion.

use super::*;
use crate::layout::metrics;
use std::ops::ControlFlow;

/// **Whether a child of a region is content** — what scrolls — rather than a layer over it: every
/// child not placed over the region (a [pinned](ScrollRegion::pinned) one is placed), hidden ones
/// included. The one rule every walk of the region's children asks.
pub(super) fn is_content(child: &dyn Component) -> bool {
    !crate::component::is_positioned(child)
}

impl ScrollRegion {
    /// Visit each projected content row's path, count and cumulative height in visual order.
    /// The caller can stop once the next row will not fit in the viewport.
    pub(crate) fn visit_projected_content(
        base: &Base,
        mut visit: impl FnMut(&[usize], usize, f64) -> ControlFlow<()>,
    ) {
        let top = base.content_rect().loc.y - base.bounds.loc.y;
        let mut bottom = top;
        let mut count = 0;
        let _ = visit_content_rows(base, 0.0, top, &mut Vec::new(), &mut |path, edge| {
            bottom = bottom.max(edge);
            count += 1;
            visit(path, count, bottom - top)
        });
    }

    /// The content children — what scrolls: every child that [is content](is_content).
    pub(super) fn content(&self) -> impl Iterator<Item = &crate::WidgetModel> {
        self.base
            .children
            .iter()
            .filter(|child| is_content(child.as_ref()))
    }

    /// The travel area includes the visible part even when the content is shorter.
    pub(super) fn content_extent(&self) -> f64 {
        self.base.content_size().h.max(self.viewport().size.h)
    }
    pub(super) fn content_extent_x(&self) -> f64 {
        self.base.content_size().w.max(self.viewport().size.w)
    }

    /// The actual content reach, before flooring to the visible area.
    pub(super) fn raw_extent(&self) -> (f64, f64) {
        let reach = self.base.content_size();
        (reach.w, reach.h)
    }
    /// How far to push the content down and right so it sits in the **middle of a region it does
    /// not fill** — `(0, 0)` unless [`reveal_align`](Self::reveal_align) is
    /// [`Center`](RevealAlign::Center) and there is leftover room on that axis.
    ///
    /// This is the other half of what "centred" means, and the half that has nothing to do with
    /// scrolling. `center_on` can only ever put the target in the middle by *moving the content
    /// past it*; when the content is smaller than the viewport there is nothing to move — the
    /// offset clamps to `0` and everything lands hard against the top-left corner. A map of one
    /// workspace, or a strip of three columns on a wide screen, is exactly that case, and pinning
    /// it to the corner is what an overview must never look like.
    ///
    /// **It centres the cursor, not the box.** When something in the subtree asks to be revealed,
    /// the pad puts *that* in the middle, so focusing the leftmost of three columns brings it to
    /// the centre and pushes its neighbours off the right edge — the same picture scrolling gives
    /// when the content is larger. Only with nothing to follow does it centre the content as a
    /// whole, which is the honest answer for a surface with no cursor in it.
    ///
    /// Deliberately **not** `justify_content: center` on the region: flexbox centring overflows
    /// equally in both directions once the content is larger, which puts the first row above the
    /// scrollable area and makes it permanently unreachable. This applies only while there is
    /// slack, so it can never do that — CSS's `safe center`, which taffy has no spelling for.
    pub(super) fn center_pad(&self) -> (f64, f64) {
        if self.reveal_align != RevealAlign::Center {
            return (0.0, 0.0);
        }
        let vp = self.viewport();
        let (content_w, content_h) = self.raw_extent();
        // Natural (pre-shift) rect of whatever asked to be seen — or, while nothing is asking, the
        // last thing that did. See `last_reveal_rect`: a grid stops asking while the pointer drives
        // its cursor, and the pad must hold rather than re-centre on the whole strip.
        let target = crate::component::reveal_target_in(self.content())
            .map(|r| {
                Rectangle::new(
                    Point::new(
                        r.loc.x + self.applied_offset_x,
                        r.loc.y + self.applied_offset,
                    ),
                    r.size,
                )
            })
            .or(self.last_reveal_rect);
        let over = self.overscroll;
        let pad = |on: bool, vp_start: f64, vp_len: f64, content: f64, tgt: Option<(f64, f64)>| {
            if !on || (content > vp_len && !over) {
                // Overflowing an axis with ends: the scroll offset does the centring, and it
                // clamps — so the first and last of anything rest against the edge instead of
                // floating in half a screen of nothing.
                return 0.0;
            }
            // **What is centred depends on whether there is anything you cannot see.**
            //
            // When the content **fits**, centre the *content*: everything is on screen, so pulling
            // one card to the middle can only push its neighbours off the edges — which is exactly
            // what an exposé must never do. The map showed a screen of empty space on the left with
            // the last column clipped on the right, because the cursor card was being centred in a
            // strip that already fitted twice over.
            //
            // When it **overflows** — only reachable here with `overscroll`, which has no ends to
            // clamp against — centre the cursor, because then there really is something off-screen
            // and following it is the whole point.
            match tgt.filter(|_| content > vp_len) {
                Some((start, len)) => vp_len / 2.0 - (start - vp_start) - len / 2.0,
                None => (vp_len - content) / 2.0,
            }
        };
        (
            pad(
                self.scrolls_x(),
                vp.loc.x,
                vp.size.w,
                content_w,
                target.map(|r| (r.loc.x, r.size.w)),
            ),
            pad(
                self.scrolls_y(),
                vp.loc.y,
                vp.size.h,
                content_h,
                target.map(|r| (r.loc.y, r.size.h)),
            ),
        )
    }
    /// The range the vertical offset may take: `[0, max]` normally.
    ///
    /// **With [`overscroll`](Self::overscroll) it gains a viewport of room at each end.** Without
    /// that the wheel is dead on an overscrolling surface: the position is carried by the centring
    /// pad, the content usually fits, so `max_offset` is `0`, the range is a single point and every
    /// notch is a no-op. A viewport either side is enough to look past anything and bounded enough
    /// that the view cannot be flicked off into empty space.
    pub(super) fn offset_bounds_y(&self) -> (f64, f64) {
        let max = self.max_offset();
        // **Overscroll is a cushion past the ends, and content that fits has no ends.** Applied
        // unconditionally it handed a full viewport of travel in each direction to a map with
        // nothing off screen, so the wheel carried the whole picture out of the window and there
        // was no way back but the keyboard.
        match self.overscroll && self.scrolls_y() && max > 0.0 {
            true => {
                let span = self.viewport().size.h;
                (-span, max + span)
            }
            false => (0.0, max),
        }
    }
    /// The horizontal counterpart of [`offset_bounds_y`](Self::offset_bounds_y).
    pub(super) fn offset_bounds_x(&self) -> (f64, f64) {
        let max = self.max_offset_x();
        match self.overscroll && self.scrolls_x() && max > 0.0 {
            true => {
                let span = self.viewport().size.w;
                (-span, max + span)
            }
            false => (0.0, max),
        }
    }
    /// Largest valid vertical offset (≥ 0). Always 0 when the vertical axis is
    /// disabled. When a horizontal bar shows it reserves that bar's gutter, so the
    /// user can scroll the last row fully **above** the bar instead of leaving it
    /// half-hidden in the gutter — the effective viewport is `viewport_h − gutter`.
    pub(super) fn max_offset(&self) -> f64 {
        if !self.scrolls_y() {
            return 0.0;
        }
        (self.base.content_size().h - self.viewport().size.h).max(0.0)
    }
    /// Largest valid horizontal offset (≥ 0). Always 0 when the horizontal axis is
    /// disabled. Reserves the vertical bar's gutter (when it shows) so the last
    /// column can clear the bar.
    pub(super) fn max_offset_x(&self) -> f64 {
        if !self.scrolls_x() {
            return 0.0;
        }
        (self.base.content_size().w - self.viewport().size.w).max(0.0)
    }

    /// First test the full box. One bar can make the other necessary, but bars
    /// must never keep each other alive once the content fits the full box.
    /// The room kept on the right and at the bottom: each bar's that shows, and the right one
    /// always while the gutter is [stable](ScrollbarGutter::Stable).
    pub(super) fn gutters(&self) -> (f64, f64) {
        let (right, bottom) = self.bars();
        let kept = |kept: bool| match kept {
            true => scrollbar_gutter(self.base.font),
            false => 0.,
        };
        (kept(right || self.keeps_right_gutter()), kept(bottom))
    }

    /// Whether the right gutter is kept with no bar in it.
    fn keeps_right_gutter(&self) -> bool {
        self.scrollbars && self.gutter == ScrollbarGutter::Stable && self.user_scrolls_y()
    }

    /// **Which bars show** — the right one and the bottom one — each where its content overflows
    /// the room the other leaves.
    fn bars(&self) -> (bool, bool) {
        if !self.scrollbars {
            return (false, false);
        }
        let size = self.base.bounds.size;
        let content = self.base.content_size();
        let gutter = scrollbar_gutter(self.base.font);
        let room = |shown: bool| if shown { gutter } else { 0. };
        let right = |bottom| self.user_scrolls_y() && content.h > size.h - room(bottom) + 0.5;
        let bottom = |right| self.user_scrolls_x() && content.w > size.w - room(right) + 0.5;
        let stable = self.keeps_right_gutter();
        (right(bottom(stable)), bottom(stable || right(false)))
    }

    /// The same usable rectangle for painting, revealing, dragging and clamping.
    pub(super) fn viewport(&self) -> Rectangle {
        let mut viewport = self.base.bounds;
        let (right, bottom) = self.gutters();
        viewport.size.w = (viewport.size.w - right).max(0.);
        viewport.size.h = (viewport.size.h - bottom).max(0.);
        viewport
    }

    pub(super) fn shows_v_bar(&self) -> bool {
        self.bars().0
    }
    pub(super) fn shows_h_bar(&self) -> bool {
        self.bars().1
    }

    /// The vertical scrollbar thumb rect (in viewport space), or `None` when the
    /// content fits. The track stops short of the horizontal bar's gutter when both
    /// show, so the two never overlap in the bottom-right corner.
    pub(super) fn thumb_rect(&self) -> Option<Rectangle> {
        // `scrollbars(false)` means no bar: no thumb drawn, none to grab, and no gutter reserved.
        // Gating only the gutter left the bar painted — visible, draggable, and taking no space.
        if !self.shows_v_bar() {
            return None;
        }
        let vp = self.base.bounds;
        let content_h = self.content_extent();
        let track_h = self.viewport().size.h;
        let thumb_h = ((track_h / content_h) * track_h)
            .max(f64::from(
                metrics().scroll_region.min_thumb.resolve(self.base.font),
            ))
            .min(track_h);
        let max_off = self.max_offset();
        let frac = if max_off > 0.0 {
            (self.scroll_offset.get_untracked() as f64 / max_off).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_y = vp.loc.y + (track_h - thumb_h) * frac;
        let thumb_x = vp.loc.x + vp.size.w
            - f64::from(
                metrics()
                    .scroll_region
                    .scrollbar_width
                    .resolve(self.base.font),
            )
            - SCROLLBAR_EDGE_INSET;
        Some(Rectangle::new(
            Point::new(thumb_x, thumb_y),
            Size::new(
                f64::from(
                    metrics()
                        .scroll_region
                        .scrollbar_width
                        .resolve(self.base.font),
                ),
                thumb_h,
            ),
        ))
    }
    /// The thumb's **grab lane** — the visible 8px thumb centered inside a wider
    /// `widgets.scroll_region.thumb_hit_width` click/hover target at the right edge (at the thumb's y), so a
    /// thin thumb is still easy to grab. `None` when not scrollable. Used for
    /// press/hover hit-testing; [`thumb_rect`](Self::thumb_rect) is the painted
    /// (thin) thumb.
    pub(super) fn thumb_hit_rect(&self) -> Option<Rectangle> {
        let t = self.thumb_rect()?;
        let lane_x = self.base.bounds.loc.x + self.base.bounds.size.w
            - f64::from(
                metrics()
                    .scroll_region
                    .thumb_hit_width
                    .resolve(self.base.font),
            );
        Some(Rectangle::new(
            Point::new(lane_x, t.loc.y),
            Size::new(
                f64::from(
                    metrics()
                        .scroll_region
                        .thumb_hit_width
                        .resolve(self.base.font),
                ),
                t.size.h,
            ),
        ))
    }
    /// The **horizontal** scrollbar thumb rect (bottom edge, viewport space), or
    /// `None` when the content fits horizontally. Mirrors [`thumb_rect`](Self::thumb_rect).
    pub(super) fn h_thumb_rect(&self) -> Option<Rectangle> {
        if !self.shows_h_bar() {
            return None;
        }
        let vp = self.base.bounds;
        let content_w = self.content_extent_x();
        let track_w = self.viewport().size.w;
        let thumb_w = ((track_w / content_w) * track_w)
            .max(f64::from(
                metrics().scroll_region.min_thumb.resolve(self.base.font),
            ))
            .min(track_w);
        let max_off = self.max_offset_x();
        let frac = if max_off > 0.0 {
            (self.scroll_offset_x.get_untracked() as f64 / max_off).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_x = vp.loc.x + (track_w - thumb_w) * frac;
        let thumb_y = vp.loc.y + vp.size.h
            - f64::from(
                metrics()
                    .scroll_region
                    .scrollbar_width
                    .resolve(self.base.font),
            )
            - SCROLLBAR_EDGE_INSET;
        Some(Rectangle::new(
            Point::new(thumb_x, thumb_y),
            Size::new(
                thumb_w,
                f64::from(
                    metrics()
                        .scroll_region
                        .scrollbar_width
                        .resolve(self.base.font),
                ),
            ),
        ))
    }
    /// The horizontal thumb's **grab lane** (a wider `widgets.scroll_region.thumb_hit_width`-tall target at
    /// the bottom edge). `None` when not scrollable horizontally.
    pub(super) fn h_thumb_hit_rect(&self) -> Option<Rectangle> {
        let t = self.h_thumb_rect()?;
        let lane_y = self.base.bounds.loc.y + self.base.bounds.size.h
            - f64::from(
                metrics()
                    .scroll_region
                    .thumb_hit_width
                    .resolve(self.base.font),
            );
        Some(Rectangle::new(
            Point::new(t.loc.x, lane_y),
            Size::new(
                t.size.w,
                f64::from(
                    metrics()
                        .scroll_region
                        .thumb_hit_width
                        .resolve(self.base.font),
                ),
            ),
        ))
    }
    /// Is `pos` over a scrollbar lane — thumb or track — of an axis that actually scrolls?
    ///
    /// One definition, used by hover here and by the paging press, so the two can never disagree
    /// about where the scrollbar is.
    pub(super) fn in_scrollbar_lane(&self, pos: Point, vp: Rectangle) -> bool {
        if !vp.contains(pos) {
            return false;
        }
        let vertical = self.thumb_rect().is_some()
            && pos.x
                >= vp.loc.x + vp.size.w
                    - f64::from(
                        metrics()
                            .scroll_region
                            .thumb_hit_width
                            .resolve(self.base.font),
                    );
        let horizontal = self.h_thumb_rect().is_some()
            && pos.y
                >= vp.loc.y + vp.size.h
                    - f64::from(
                        metrics()
                            .scroll_region
                            .thumb_hit_width
                            .resolve(self.base.font),
                    );
        vertical || horizontal
    }
    /// A press, before the children: end any stale gesture, then try the scrollbar lanes.
    pub(super) fn press_capture(&mut self, pos: Point, vp: Rectangle, cause: &Event) -> Handled {
        {
            let pos = &pos;
            // A fresh press means any previous gesture is over — so a grab can never survive
            // one, even if this region never saw the release that should have ended it.
            //
            // It should always see that release: `PointerReleased` is part of the pointer set
            // a host owes any tree it mounts, and `release_grabs` below does not care where
            // the release landed. But a host that forwards a subset produces a thumb welded to
            // the cursor with no way back, and that has now happened in three different
            // surfaces. The widget stops being the thing that pays for it: the worst a missing
            // release can do here is survive until the next click.
            self.release_grabs();
            // Grab the thumb via its wider hit lane (the thin visible thumb is
            // easy to miss); `thumb_grab` stores the grab point relative to the
            // *visible* thumb top so the cursor stays pinned to it.
            if let Some(hit) = self.thumb_hit_rect()
                && hit.contains(*pos)
            {
                let t = self.thumb_rect().expect("scrollable: thumb exists");
                self.thumb_grab = Some(pos.y - t.loc.y);
                self.thumb_hovered = true;
                self.base.mark_needs_paint();
                return Handled::Yes;
            }
            if let Some(hit) = self.h_thumb_hit_rect()
                && hit.contains(*pos)
            {
                let t = self.h_thumb_rect().expect("scrollable-x: thumb exists");
                self.h_thumb_grab = Some(pos.x - t.loc.x);
                self.h_thumb_hovered = true;
                self.base.mark_needs_paint();
                return Handled::Yes;
            }
            // Click in the scrollbar TRACK but off the thumb → page toward the
            // click (a screenful in that direction), the standard scrollbar
            // affordance — and ARM the press-and-hold repeat: holding the press
            // keeps paging (see `tick`) until release. The thumb-grab checks
            // above already returned for a hit on the thumb itself, so reaching
            // here means the empty track.
            if self.thumb_rect().is_some() {
                let lane_x = vp.loc.x + vp.size.w
                    - f64::from(
                        metrics()
                            .scroll_region
                            .thumb_hit_width
                            .resolve(self.base.font),
                    );
                if pos.x >= lane_x && vp.contains(*pos) {
                    self.page_toward(false, *pos, Some(cause));
                    self.track_repeat.set(Some(TrackRepeat {
                        horizontal: false,
                        pos: *pos,
                        since: crate::clock::now(),
                    }));
                    return Handled::Yes;
                }
            }
            if self.h_thumb_rect().is_some() {
                let lane_y = vp.loc.y + vp.size.h
                    - f64::from(
                        metrics()
                            .scroll_region
                            .thumb_hit_width
                            .resolve(self.base.font),
                    );
                if pos.y >= lane_y && vp.contains(*pos) {
                    self.page_toward(true, *pos, Some(cause));
                    self.track_repeat.set(Some(TrackRepeat {
                        horizontal: true,
                        pos: *pos,
                        since: crate::clock::now(),
                    }));
                    return Handled::Yes;
                }
            }
            // Not a scrollbar gesture: let it through. The children are walked by `dispatch`,
            // and the region's `Overflow::Scroll` already stops a press outside the viewport reaching content
            // that has been scrolled out of sight.
            Handled::No
        }
    }
    /// A move, before the children: hover state and the scrollbar lanes, then any drag in flight.
    pub(super) fn move_capture(&mut self, pos: Point, vp: Rectangle, cause: &Event) -> Handled {
        {
            let pos = &pos;
            // Track thumb-lane hover for the highlight affordance. A drag in
            // progress keeps handling moves even after the cursor leaves.
            let lane_hit = self.thumb_hit_rect().is_some_and(|h| h.contains(*pos));
            if lane_hit != self.thumb_hovered {
                self.thumb_hovered = lane_hit;
                self.base.mark_needs_paint();
            }
            let h_lane_hit = self.h_thumb_hit_rect().is_some_and(|h| h.contains(*pos));
            if h_lane_hit != self.h_thumb_hovered {
                self.h_thumb_hovered = h_lane_hit;
                self.base.mark_needs_paint();
            }
            let drag = |at: f64, grab: f64, track: f64, thumb: f64, max: f64| {
                if track > thumb {
                    (((at - grab) / (track - thumb)).clamp(0., 1.) * max) as f32
                } else {
                    0.
                }
            };
            if let Some(grab) = self.thumb_grab
                && let Some(thumb) = self.thumb_rect()
            {
                let to = drag(
                    pos.y - vp.loc.y,
                    grab,
                    self.viewport().size.h,
                    thumb.size.h,
                    self.max_offset(),
                );
                self.set_offset_y(to, Some(cause));
                Handled::Yes
            } else if let Some(grab) = self.h_thumb_grab
                && let Some(thumb) = self.h_thumb_rect()
            {
                let to = drag(
                    pos.x - vp.loc.x,
                    grab,
                    self.viewport().size.w,
                    thumb.size.w,
                    self.max_offset_x(),
                );
                self.set_offset_x(to, Some(cause));
                Handled::Yes
            } else if let Some(held) = self.track_repeat.get_untracked() {
                // A held track press is a grab: track the cursor (the repeat
                // pages toward wherever it is now) and consume the move.
                self.track_repeat
                    .set(Some(TrackRepeat { pos: *pos, ..held }));
                Handled::Yes
            } else if self.in_scrollbar_lane(*pos, vp) {
                // The cursor is over a scrollbar lane, so the lane owns it: without this the
                // move falls through and the row *underneath* the scrollbar lights up as
                // hovered, which reads as pointing at content the user is not pointing at.
                // The whole lane, not just the thumb — the track is part of the control (a
                // press there pages), so it is not content either.
                Handled::Yes
            } else {
                // No drag in flight: the children get it (walked by `dispatch`, and skipped
                // entirely when the cursor is outside this region — see `Overflow::Scroll`).
                Handled::No
            }
        }
    }

    /// Cap the height at the first [`visible_children`](Self::visible_children) content children,
    /// in visual order. A hidden or positioned child takes no place in that count.
    pub(super) fn fit_visible_children(&mut self) {
        let Some(count) = self.base.visible_rows() else {
            return;
        };
        if count == 0 {
            self.base.measure_rows(Some(0.0));
            return;
        }
        let content = self.base.content_rect();
        let top = content.loc.y - self.base.bounds.loc.y;
        let inset = self.base.bounds.size.h - content.size.h;
        let height = self
            .base
            .laid_out_boxes()
            .iter()
            .take(count)
            .map(|(_, child)| {
                let bounds = child.base().offset_box();
                bounds.loc.y + bounds.size.h
            })
            .reduce(f64::max)
            .map(|bottom| ((bottom - top).max(0.0) + inset) as f32);
        self.base.measure_rows(height);
    }
}

fn visit_content_rows(
    base: &Base,
    origin: f64,
    last_edge: f64,
    path: &mut Vec<usize>,
    visit: &mut impl FnMut(&[usize], f64) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let rows = base.laid_out_boxes();
    let mut rows = rows.iter().peekable();
    while let Some((steps, child)) = rows.next() {
        let child = child.base();
        let bounds = child.offset_box();
        let origin = origin + bounds.loc.y;
        let edge = origin + bounds.size.h;
        let edge = if rows.peek().is_none() {
            edge.max(last_edge)
        } else {
            edge
        };
        let depth = path.len();
        path.extend(steps);
        // A column holding a list where one thing goes is a box of its own: its rows are in it.
        if child.projects_children() {
            visit_content_rows(child, origin, edge, path, visit)?;
        } else {
            visit(path, edge)?;
        }
        path.truncate(depth);
    }
    ControlFlow::Continue(())
}
