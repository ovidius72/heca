//! Builders for ScrollRegion.

use super::*;

#[heca_grid_ui_macros::props]
impl ScrollRegion {
    /// A new vertical scroll region.
    pub fn new() -> Self {
        // Deliberately NOT focusable / not a tab-stop and it binds NO keys: heca is
        // tmux-style, so plain keys belong to the underlying app (terminal/editor).
        // Keyboard scrolling is driven by the HOST through prefix-gated, configurable
        // scroll actions that call `scroll_to`/`scroll_by`/`ensure_visible` — never by
        // the widget swallowing raw keys.
        let mut base = Base::new();
        // Where the content sits follows where it wants to sit through the library's glide, and
        // the new place is put on the children when it moves: nothing checks it every frame.
        let aim = signal(Point::default());
        let shift = base.glide(
            aim,
            crate::animation::Glide::new(crate::Timing::theme(|theme| {
                theme.widgets.scroll_region.glide
            })),
        );
        base.on_change(
            move || shift.get(),
            |region: &mut Self, _| region.sync_shift(),
        );
        // **A held track press pages again on its own**, and **a wheel gesture ends on silence** —
        // each a moment the library wakes for, never a count kept every frame.
        let (track_repeat, wheel_end) = (signal(None::<TrackRepeat>), signal(None));
        let repeats = base.timer(move || match track_repeat.get() {
            Some(held) => {
                let (done, next) = held.due();
                (done, Some(next))
            }
            None => (0, None),
        });
        base.on_change(
            move || repeats.get(),
            move |region: &mut Self, done| {
                if let (true, Some(held)) = (done > 0, track_repeat.get_untracked()) {
                    region.page_toward(held.horizontal, held.pos, None);
                }
            },
        );
        let silent = base.timer(move || match wheel_end.get() {
            Some(at) => match crate::clock::now() >= at {
                true => (true, None),
                false => (false, Some(at - crate::clock::now())),
            },
            None => (false, None),
        });
        base.on_change(
            move || silent.get(),
            |region: &mut Self, ended| {
                if ended {
                    region.end_scroll(None);
                }
            },
        );
        Self {
            base,
            attention: None,
            follow_bottom: false,
            previous_bottom: 0.0,
            reveal_align: RevealAlign::default(),
            overscroll: false,
            scrollbars: true,
            gutter: ScrollbarGutter::default(),
            aim,
            shift,
            glides: false,
            landed: false,
            scroll_offset: signal(0.0),
            shared_y: false,
            shared_x: false,
            scroll_offset_x: signal(0.0),
            applied_offset: 0.0,
            applied_offset_x: 0.0,
            thumb_grab: None,
            h_thumb_grab: None,
            thumb_hovered: false,
            h_thumb_hovered: false,
            track_repeat,
            on_scroll_start: None,
            on_scroll: None,
            on_scroll_end: None,
            scrolling: false,
            last_revealed: Vec::new(),
            last_reveal_viewport: None,
            reveal_paused: false,
            anchor: None,
            last_reveal_rect: None,
            wheel_end,
        }
        .direction(Direction::Column)
        // A scroll viewport must be allowed to be SMALLER than its content — that
        // is the whole point of it. Flexbox defaults fight this twice: a flex item's
        // `min-height` is `auto` (= its content size) and this crate sets
        // `flex_shrink: 0` so explicit widget sizes are never squished. Left at the
        // defaults, a region inside a bounded parent (a sized `Dialog` panel) grows
        // to its content and **overflows the panel instead of scrolling** — no
        // overflow, so no scrollbar. Opting out of both here means a region scrolls
        // wherever it is put, without every caller having to know this.
        .min_width(Length::Px(0.0))
        .min_height(Length::Px(0.0))
        .shrink(1.0)
        // Breathing room so the first and last rows don't sit flush against the
        // clip edge, and a real gap between children — rows that touch are hard to
        // scan. Both are theme SPACING TOKENS, not literals, so they scale with the
        // font, the size variant and UI zoom (a px value tuned at one font size is
        // wrong at every other). A caller can still override either.
        .padding_y(Spacing::S2)
        .gap(Spacing::S3)
        // A viewport: what it holds keeps its own size and is cut to the region, so a press or a
        // move outside it never reaches content scrolled out of sight. Down by default.
        .vertical()
    }
    /// **The vertical scroll offset, in your signal** (content px, `0` = top) — shared both ways,
    /// as a `value` is: the region writes where it scrolled to, and an offset you write is where
    /// it scrolls on the next layout, clamped to its content. Unset, the region keeps its own.
    ///
    /// ```ignore
    /// let offset = signal(0.0);
    /// ScrollRegion::new().scroll_offset(offset).child(rows);   // offset.set(0.0) scrolls to the top
    /// ```
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn scroll_offset(mut self, offset: Signal<f32>) -> Self {
        self.shared_y = true;
        self.scroll_offset = offset;
        self.base.relayout_on(offset);
        self
    }

    /// **The horizontal scroll offset, in your signal** — as [`scroll_offset`](Self::scroll_offset),
    /// for a region that scrolls sideways.
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn scroll_offset_x(mut self, offset: Signal<f32>) -> Self {
        self.shared_x = true;
        self.scroll_offset_x = offset;
        self.base.relayout_on(offset);
        self
    }

    /// Place a widget above the content, fixed to this viewport. An [`EdgeHint`](crate::widgets::EdgeHint)
    /// takes its region's facts automatically. A custom pin can take them as its factory argument;
    /// a plain decoration installs no attention observer. A described child uses `slot: "pinned"`.
    ///
    /// ```
    /// use heca_grid_ui::prelude::*;
    /// use heca_grid_ui::widgets::{PinnedScroll, RevealEdge};
    /// let _list = ScrollRegion::new().child(Label::new("Build")).pinned(|pin: PinnedScroll| {
    ///     Button::from("Next alert")
    ///         .hidden(move || pin.facts().attention_below == 0)
    ///         .on_click(move |_| pin.reveal(RevealEdge::Below))
    /// });
    /// ```
    #[heca_grid_ui_macros::host_only("a child: use `children`")]
    pub fn pinned<M>(mut self, child: impl IntoPinned<M>) -> Self {
        let child = child.in_region(&mut self).fill_parent();
        if let Some(pin) = child.base().pinned_to {
            pin.set(Some(self.pinned_scroll()));
        }
        self.base.children.push(child);
        self
    }

    /// Called when scrolling begins. Observing is optional: the region owns wheel and track input.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_scroll_start(mut self, f: impl for<'a> Fn(ScrollInfo<'a>) + 'static) -> Self {
        self.on_scroll_start = Some(Box::new(f));
        self
    }
    /// Called on **every** position change, with the full [`ScrollInfo`].
    ///
    /// This fires as fast as the input arrives — once per wheel notch, once per pointer move during
    /// a thumb drag. Do cheap things here and put anything expensive in
    /// [`on_scroll_end`](Self::on_scroll_end).
    ///
    /// ```ignore
    /// ScrollRegion::new().both()
    ///     .on_scroll(|s| gutter.set(s.offset_y / s.max_y))          // cheap, every frame
    ///     .on_scroll_end(|s| {
    ///         // `event` is None when our own `scroll_to` moved it — don't react to ourselves.
    ///         if s.event.is_some() && s.offset_y == s.max_y { load_more(); }
    ///     })
    /// ```
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_scroll(mut self, f: impl for<'a> Fn(ScrollInfo<'a>) + 'static) -> Self {
        self.on_scroll = Some(Box::new(f));
        self
    }
    /// Called when scrolling **settles**: the release that ends a thumb drag or a held track press,
    /// or `widgets.scroll_region.wheel_idle_end` seconds after the last wheel movement.
    ///
    /// A wheel gesture has no release — the browsers' `scrollend` waits for a pause for the same
    /// reason — so this one is a timer, and the region keeps asking for frames until it fires.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_scroll_end(mut self, f: impl for<'a> Fn(ScrollInfo<'a>) + 'static) -> Self {
        self.on_scroll_end = Some(Box::new(f));
        self
    }
    /// Keep the bottom visible after content grows, only while already at the bottom.
    /// Disabled by default. Scrolling up suspends following; returning to the bottom resumes it.
    #[heca_grid_ui_macros::prop]
    pub fn follow_bottom(mut self, follow: bool) -> Self {
        self.follow_bottom = follow;
        self
    }

    /// **Scroll down, by the user** — `overflow_y: Scroll`, `overflow_x: Clip`. The default.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is `overflow_y`"
    )]
    pub fn vertical(self) -> Self {
        self.overflow_y(crate::Overflow::Scroll)
            .overflow_x(crate::Overflow::Clip)
    }
    /// **Scroll across, by the user** — `overflow_x: Scroll`, `overflow_y: Clip`.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is `overflow_x`"
    )]
    pub fn horizontal(self) -> Self {
        self.overflow_x(crate::Overflow::Scroll)
            .overflow_y(crate::Overflow::Clip)
    }
    /// **Scroll both ways, by the user** — `overflow: Scroll`.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is `overflow`"
    )]
    pub fn both(self) -> Self {
        self.overflow(crate::Overflow::Scroll)
    }
    /// **What it does past its box across** (CSS `overflow-x`): `Scroll` the user moves it,
    /// `Hidden` only code does, `Clip` it does not move. The same as
    /// [`LayoutExt::overflow_x`], reachable from a description.
    #[heca_grid_ui_macros::prop]
    pub fn overflow_x(self, overflow: impl crate::builders::IntoLive<crate::Overflow>) -> Self {
        LayoutExt::overflow_x(self, overflow)
    }
    /// **What it does past its box down** (CSS `overflow-y`) — see
    /// [`overflow_x`](Self::overflow_x).
    #[heca_grid_ui_macros::prop]
    pub fn overflow_y(self, overflow: impl crate::builders::IntoLive<crate::Overflow>) -> Self {
        LayoutExt::overflow_y(self, overflow)
    }
    /// **How many of its children it shows before it scrolls**: its height is that many of its
    /// content children, measured — rows of any height show exactly `count` — with its padding
    /// around them. A count or a value that changes (`Signal<usize>`, a function). The same
    /// capability as [`List::visible_items`](crate::widgets::List::visible_items), for a region
    /// whose children are already built.
    ///
    /// The height follows the children measured by the previous layout, so content that changes
    /// size settles on the next pass.
    #[heca_grid_ui_macros::host_only("a live count, which static data cannot drive")]
    pub fn visible_children(mut self, count: impl crate::builders::IntoLive<usize>) -> Self {
        self.base.limit_rows(count.into_live());
        self
    }

    /// **Hold the point at this share of the content at the middle of the viewport**, on each axis
    /// that scrolls — a share or one that changes (a `Signal`, a function reading signals). `0.0`
    /// is the content's start, `1.0` its end, and `0.25` a quarter of the way along: a strip of
    /// four items with the middle of its second item centred is `0.375`. The region resolves it
    /// against its own content, so the caller works out no pixel; a change moves the content
    /// through the region's glide when it is [smooth](Self::smooth_scroll), and the first place is
    /// taken at once. The anchor owns the axes it moves: an offset written there is not used.
    ///
    /// SwiftUI `scrollPosition(id:anchor: .center)`, with a share rather than an item, so a point
    /// between two items can be centred too.
    ///
    /// ```ignore
    /// ScrollRegion::new()
    ///     .overflow_x(Overflow::Hidden)       // moved by code, never by the wheel
    ///     .smooth_scroll(true)
    ///     .scroll_anchor(move || middle.get() / count.get() as f32)
    ///     .child(row)
    /// ```
    #[heca_grid_ui_macros::host_only("a live share, which static data cannot drive")]
    pub fn scroll_anchor(mut self, share: impl crate::builders::IntoLive<f32>) -> Self {
        let share = share.into_live();
        if share.changes() {
            let follow = share.clone();
            self.base.on_change(
                move || follow.now(),
                |region: &mut Self, _| region.sync_shift(),
            );
        }
        self.anchor = Some(share);
        self
    }

    /// Where the followed descendant is put (default [`RevealAlign::Minimal`]).
    #[heca_grid_ui_macros::prop]
    pub fn reveal_align(mut self, align: RevealAlign) -> Self {
        self.reveal_align = align;
        self
    }
    /// How this region places the descendant it follows.
    pub fn clone_reveal_align(&self) -> RevealAlign {
        self.reveal_align
    }
    /// Let the view move **past the ends of its content**, so a centred target reaches the middle
    /// even when there is nothing on one side of it to fill the space.
    ///
    /// This is the difference between an axis that has ends and one that does not. A stack of
    /// workspaces has a top and a bottom: the first one rests against the top edge, because half a
    /// screen of nothing above it is not information. A strip of columns is a ribbon that runs off
    /// both sides: the leftmost column still comes to the centre when you focus it, with empty
    /// space to its left, because "the focused one is in the middle" is the whole grammar of the
    /// surface and an exception at the ends breaks it.
    ///
    /// Off by default — every list keeps stopping at its content, which is what a list should do.
    /// Only meaningful together with [`RevealAlign::Center`].
    #[heca_grid_ui_macros::prop]
    pub fn overscroll(mut self, on: bool) -> Self {
        self.overscroll = on;
        self
    }
    /// Whether the view may move past the ends of its content.
    pub fn clone_overscroll(&self) -> bool {
        self.overscroll
    }
    /// Whether a scrollbar may appear (default `true`).
    ///
    /// Turning it off removes the thumb **and the gutter it reserves**, so the content gets the
    /// full width back rather than a bar-shaped strip of nothing. Both, because reserving room for
    /// a bar that never draws is the same bug as drawing one nobody wants.
    ///
    /// For a surface where the bar carries no information: a map positioned by where the cursor is
    /// has no "how far down am I" to report — the picture already says it — and a bar across it
    /// reads as a divider between things that are not divided.
    #[heca_grid_ui_macros::prop]
    pub fn scrollbars(mut self, on: bool) -> Self {
        self.scrollbars = on;
        self
    }
    /// Whether a scrollbar may appear.
    pub fn clone_scrollbars(&self) -> bool {
        self.scrollbars
    }
    /// **Keep the scrollbar's room while nothing scrolls** (CSS `scrollbar-gutter`; default
    /// [`ScrollbarGutter::Auto`]). [`Stable`](ScrollbarGutter::Stable) keeps it on a side the user
    /// scrolls, so the region is as wide whether its content scrolls or not.
    #[heca_grid_ui_macros::prop]
    pub fn scrollbar_gutter(mut self, gutter: ScrollbarGutter) -> Self {
        self.gutter = gutter;
        self
    }
    /// When the region keeps its scrollbar's room.
    pub fn clone_scrollbar_gutter(&self) -> ScrollbarGutter {
        self.gutter
    }
    /// **Glide the view to where it is going**, instead of jumping there — CSS
    /// `scroll-behavior: smooth`. How quickly is the theme's `widgets.scroll_region.glide`.
    ///
    /// It smooths **where the content sits**, which is the scroll offset *and* the centring pad
    /// together — animating only the offset would leave the pad snapping underneath it, and the
    /// two would visibly disagree on a surface using both.
    ///
    /// A wheel notch and a thumb drag are **never** eased: they have to track the input one to one
    /// or the region feels like it is lagging behind the finger. What eases is the view moving on
    /// its own — following a cursor, a programmatic `scroll_to`.
    ///
    /// Off by default: a list jumps.
    ///
    /// ```ignore
    /// ScrollRegion::new().smooth_scroll(true).child(map)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn smooth_scroll(mut self, on: bool) -> Self {
        self.glides = on;
        self
    }
    /// Whether the view glides to where it is going rather than jumping.
    pub fn clone_smooth_scroll(&self) -> bool {
        self.glides
    }
}
