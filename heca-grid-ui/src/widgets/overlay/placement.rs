use super::*;

#[derive(PartialEq)]
struct PositionWatch;

impl Overlay {
    pub(super) fn with_position(mut self, position: LiveValue<OverlayPosition>) -> Self {
        if position.changes() {
            let followed = position.clone();
            self.base.relayout_on_as(PositionWatch, move || {
                followed.now();
            });
        } else {
            self.base.unfollow(&PositionWatch);
        }
        self.position = position;
        self.placed_at.set(None);
        self
    }

    /// The tooltip declares its floating position once and writes each new trigger position there.
    pub(crate) fn follow_floating_position(self, position: Signal<OverlayPosition>) -> Self {
        self.hug_panel(position.into_live())
    }

    pub(super) fn anchor_panel(self, anchor: LiveValue<Rectangle>) -> Self {
        self.hug_panel(anchor.map(|anchor| OverlayPosition::Anchored {
            anchor,
            gap: crate::style::Space::theme(crate::measure!(widgets.overlay.anchor_gap)),
        }))
    }

    pub(super) fn point_panel(
        self,
        point: LiveValue<Point>,
        inset: crate::style::Space,
        centered: bool,
    ) -> Self {
        self.hug_panel(point.map(move |point| OverlayPosition::AtPoint {
            point,
            inset,
            centered,
        }))
    }

    /// Place the panel for an anchored overlay by baking the placement offset into
    /// the panel child's bounds (the same subtree-shift trick `Select`/`ScrollRegion`
    /// use). Idempotent: the target is absolute, so re-running never compounds.
    pub(super) fn place_panel(&mut self, position: OverlayPosition) {
        // The window as layout knows it — right on the first layout after opening; the size the
        // last paint saw only before any layout has run.
        let viewport = match crate::layout::viewport() {
            known if known.w.is_finite() && known.h.is_finite() => known,
            _ => self.viewport.get(),
        };
        let area = self.base.bounds;
        let font = self.base.font;
        // Where the placement puts the panel stands, and is only kept inside the window; its edge
        // is inside its box.
        let keep_inside = |mut r: Rectangle, window: Size| {
            let fit = |at: f64, size: f64, room: f64| {
                if room < size {
                    at
                } else {
                    at.clamp(0.0, room - size)
                }
            };
            r.loc.x = fit(r.loc.x, r.size.w, window.w);
            r.loc.y = fit(r.loc.y, r.size.h, window.h);
            r
        };
        let Some(child) = self.base.child_in_area(PANEL_AREA) else {
            return;
        };
        let current = child.base().bounds;
        if current.size == Size::new(0.0, 0.0) {
            return; // Not laid out yet — nothing to place.
        }
        let target = match position {
            // The layer fills the window, so its own box is the window — known at layout, the
            // frame the panel is born in, rather than after a first paint (which drew a newly built
            // panel centred for one frame and then jumped it up).
            OverlayPosition::Top => {
                let mut placed = keep_inside(place::place_top(current, area.size, font), area.size);
                placed.loc.y += area.loc.y;
                placed
            }
            placed => match placed.place(current.size, viewport, font) {
                Some(target) => keep_inside(target, viewport),
                None => return,
            },
        };
        place_floating(child.as_mut(), target.loc);
        // **A frame only when the place changed.** Every layout puts the panel back where the
        // engine lays it out, and this moves it to its place again — usually the same place. Asking
        // for a frame on every such move kept the window drawing without pause whenever anything
        // was laid out each frame (the exposé open), for a notification layer with nothing in it.
        if self.placed_at.replace(Some(target)) != Some(target) {
            self.base.mark_needs_paint();
        }
    }
}

impl Overlay {
    /// **The room the panel has.** A centred or top layer fills the window, so it is the layer's
    /// box inside its margin. A panel that places itself has the window, less the air its placement
    /// keeps from the window's edge on both sides — so a long tip or a wide menu wraps inside the
    /// window instead of running off it. `None` before the window is known.
    ///
    /// Returned with what a percentage of the panel's is a share of: the room itself for a layer
    /// that fills the window; the window for a panel that places itself — its layer hugs the panel,
    /// so a share of the layer would be a share of the panel's own size.
    fn panel_room(&self) -> Option<(Size, Size)> {
        let position = self.position.now_untracked();
        if !position.places_itself() {
            let layout = &self.base.style.layout;
            let font = self.base.font;
            let room = Size::new(
                (self.base.bounds.size.w
                    - f64::from(layout.pad_left(font) + layout.pad_right(font)))
                .max(0.0),
                (self.base.bounds.size.h
                    - f64::from(layout.pad_top(font) + layout.pad_bottom(font)))
                .max(0.0),
            );
            return Some((room, room));
        }
        let window = crate::layout::viewport();
        if !window.w.is_finite() || !window.h.is_finite() {
            return None;
        }
        let air = 2.0 * position.edge_air(self.base.font);
        let room = Size::new((window.w - air).max(0.0), (window.h - air).max(0.0));
        Some((room, window))
    }

    /// **The panel never needs more room than the overlay has** — its minimum and maximum width and
    /// height, in any unit, are narrowed to the room inside the overlay's margin; a panel that asks
    /// for less keeps what it asked for. CSS would write `min(22em, 100%)`; taffy cannot, so the
    /// overlay does it here, once, for every panel — a dialog's, a palette's, a plugin's.
    ///
    /// The author's limits are kept aside and narrowed from each time, so a window growing again
    /// gives the panel back what it asked for. Returns whether the panel changed.
    pub(super) fn fit_panel_to_room(&mut self) -> bool {
        let Some((room, share)) = self.panel_room() else {
            return false;
        };
        let (room_w, room_h) = (room.w as f32, room.h as f32);
        let (share_w, share_h) = (share.w as f32, share.h as f32);
        if room_w <= 0.0 || room_h <= 0.0 {
            return false;
        }
        let Some(panel) = self.base.child_in_area(PANEL_AREA) else {
            return false;
        };
        let font = panel.base().font;
        let layout = &mut panel.base_mut().style.layout;
        let now = PanelLimits {
            min_width: layout.min_width,
            max_width: layout.max_width,
            min_height: layout.min_height,
            max_height: layout.max_height,
        };
        // What the author wrote: kept from before, unless the panel's limits are no longer the ones
        // this last wrote — then the panel changed them itself, and those are the author's now.
        let authored = match self.panel_limits {
            Some((authored, fitted)) if fitted == now => authored,
            _ => now,
        };
        let px = |length: Length, share: f32| length.resolve(font, share);
        let narrow = |length: Option<Length>, room: f32, share: f32| {
            length.map(|length| match px(length, share) {
                Some(value) if value > room => Length::Px(room),
                _ => length,
            })
        };
        let fitted = PanelLimits {
            min_width: narrow(authored.min_width, room_w, share_w),
            max_width: narrow(authored.max_width, room_w, share_w),
            min_height: narrow(authored.min_height, room_h, share_h),
            max_height: narrow(authored.max_height, room_h, share_h),
        };
        self.panel_limits = Some((authored, fitted));
        if now == fitted {
            return false;
        }
        layout.min_width = fitted.min_width;
        layout.max_width = fitted.max_width;
        layout.min_height = fitted.min_height;
        layout.max_height = fitted.max_height;
        true
    }
}
