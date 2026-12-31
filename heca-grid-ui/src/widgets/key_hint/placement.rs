//! Where a hint letter goes over a target, and the universal painter that stamps
//! it. The placement vocabulary ([`HintPosition`]/[`HintStyle`]), the over/beside and fit
//! rules, and [`paint_hint_label`] — called by `paint_child` for every widget
//! carrying a letter, which is what lets any widget be pickable without a wrapper.

use super::keycap::{KeycapVariant, keycap_size, paint_keycap};
use crate::Tone;
use crate::color::Color;
use crate::component::{Component, PaintCx};
use crate::layout::metrics;
use crate::style::SpaceExt as _;
use crate::widgets::overlay::{Along, BesideSide, place_beside_in};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::SignalGet;

/// **Where a hint letter sits on its target**: one of the nine places of the target's box — its
/// four sides, its four corners and its centre — like CSS `position-area`.
///
/// It says where, not whether the letter covers the target: [`HintStyle::outside`] says that. Over
/// the target, a side or a corner is just inside that edge (the theme's insets); beside it, the
/// letter is outside that edge, flipped to the opposite one where there is no room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum HintPosition {
    /// The top edge, centred along it.
    #[default]
    Top,
    /// The bottom edge, centred along it.
    Bottom,
    /// The left edge, centred down it.
    Left,
    /// The right edge, centred down it.
    Right,
    /// The middle of the target. Always over it: a centre has no outside.
    Center,
    /// The top-left corner. Beside the target, it is above it and starts where the target starts —
    /// a link's letter above its first character.
    TopLeft,
    /// The top-right corner. Beside the target, it is above it and ends where the target ends.
    TopRight,
    /// The bottom-left corner. Beside the target, it is below it and starts where the target
    /// starts.
    BottomLeft,
    /// The bottom-right corner. Beside the target, it is below it and ends where the target ends.
    BottomRight,
}

impl HintPosition {
    /// **The side and the alignment beside the target** — `None` for the centre, which has no
    /// outside.
    fn beside(self) -> Option<(BesideSide, Along)> {
        Some(match self {
            Self::Top => (BesideSide::Top, Along::Center),
            Self::Bottom => (BesideSide::Bottom, Along::Center),
            Self::Left => (BesideSide::Left, Along::Center),
            Self::Right => (BesideSide::Right, Along::Center),
            Self::TopLeft => (BesideSide::Top, Along::Start),
            Self::TopRight => (BesideSide::Top, Along::End),
            Self::BottomLeft => (BesideSide::Bottom, Along::Start),
            Self::BottomRight => (BesideSide::Bottom, Along::End),
            Self::Center => return None,
        })
    }
}

/// **How a widget's hint keycap is drawn.**
///
/// These knobs were private fields on [`KeyHint`](super::KeyHint), which is why a letter could only
/// be drawn by wrapping a widget in one. They live on [`Base`](crate::component::Base) now, so the
/// framework draws the cap for *any* widget carrying a letter and a widget places its own.
#[derive(Clone, Debug)]
pub struct HintStyle {
    /// Where the cap sits on the target — a value the widget may change, followed at paint
    /// ([`hint_position`](crate::builders::HintExt::hint_position) takes a live one). Set through
    /// [`set_position`](Self::set_position), which checks it against [`outside`](Self::outside).
    position: heca_reactive::Signal<HintPosition>,
    /// Explicit cap font size (logical px); otherwise the picker's own size.
    pub size: Option<f32>,
    /// Cap colour override; defaults to the theme `accent`, glow included.
    pub color: Option<Color>,
    /// **What the cap MEANS, left for the theme to colour.** Overridden by
    /// [`color`](Self::color) when both are set.
    ///
    /// A literal colour cannot be written by a widget that has no theme at build time — which is
    /// every widget, since the theme arrives at paint. So a widget names a tone and the theme
    /// decides the pixels, which is the same rule every other colour in the library follows.
    pub tone: heca_reactive::Signal<Option<Tone>>,
    /// Extra horizontal move applied after placement — positive moves it right. A space, resolved
    /// against the picker's font.
    pub offset_x: crate::style::Space,
    /// Extra vertical move applied after placement — positive moves it down. A space, resolved
    /// against the picker's font.
    pub offset_y: crate::style::Space,
    /// **The named part the cap is placed against**, instead of the whole widget — CSS anchor
    /// positioning. A tall target (a dock) wears its letter on its header row this way, aligned by
    /// the layout. `None`, or a name no part carries, places it against the widget itself.
    pub anchor: Option<std::rc::Rc<str>>,
    /// **Whether the cap goes beside the target instead of over it**, so what the target shows
    /// stays readable. Set through [`set_outside`](Self::set_outside), which checks it against the
    /// position.
    outside: bool,
    /// Which halves of the place the author wrote — a widget's own default is not reported.
    written: WrittenPlace,
}

/// Which halves of a letter's place were written by the author rather than left at the widget's
/// own default.
#[derive(Clone, Copy, Debug, Default)]
struct WrittenPlace {
    position: bool,
    outside: bool,
}

impl Default for HintStyle {
    fn default() -> Self {
        Self {
            position: heca_reactive::signal(HintPosition::default()),
            size: None,
            color: None,
            tone: heca_reactive::signal(None),
            offset_x: crate::style::Space::default(),
            offset_y: crate::style::Space::default(),
            anchor: None,
            outside: false,
            written: WrittenPlace::default(),
        }
    }
}

impl HintStyle {
    /// Where the cap sits on the target now.
    pub fn position(&self) -> HintPosition {
        self.position.get_untracked()
    }

    /// The value the position is shown from, for a builder that follows a live one into it.
    pub(crate) fn position_value(&self) -> heca_reactive::Signal<HintPosition> {
        self.position
    }

    /// Whether the cap goes beside the target.
    pub fn outside(&self) -> bool {
        self.outside
    }

    /// **Put the cap beside the target (`true`) or over it (`false`)** — the author's word, for the
    /// builder and for a description alike.
    pub fn set_outside(&mut self, outside: bool) {
        self.outside = outside;
        self.written.outside = true;
        self.report_impossible_place();
    }

    /// **Put the cap at `position`** — the author's word, as a fixed value.
    pub fn set_position(&mut self, position: HintPosition) {
        heca_reactive::SignalUpdate::set(&self.position, position);
        self.position_written();
    }

    /// The author wrote the [`position`](Self::position) — fixed or live.
    pub(crate) fn position_written(&mut self) {
        self.written.position = true;
        self.report_impossible_place();
    }

    /// **A widget's own place for its letter**, the way a browser's default stylesheet gives an
    /// element its look: what the author writes afterwards replaces it, and is what gets checked.
    pub(crate) fn by_default(&mut self, position: HintPosition, outside: bool) {
        heca_reactive::SignalUpdate::set(&self.position, position);
        self.outside = outside;
    }

    /// **A centre has no outside**: an author who asks for a letter beside the centre of its target
    /// is told, and the letter is drawn over the centre. A widget's own default beside it is not a
    /// request, so a button asked for its centre just draws its letter there.
    fn report_impossible_place(&self) {
        let WrittenPlace { position, outside } = self.written;
        if position && outside && self.outside && self.position() == HintPosition::Center {
            crate::defect(
                "a hint letter cannot sit outside the centre of its target: \
                 `hint_position(Center)` with `hint_outside(true)` — it is drawn over the centre",
            );
        }
    }
}

/// **What colour a keycap is: an explicit choice, then a declared meaning, then the picker's own.**
///
/// A widget composing itself has no theme at build time, so a literal is not something it can
/// write — a tone is. It has to be resolved *before* the picker's fallback: with the fallback
/// first, `color` is always `Some` by the time the tone is consulted and the tone is silently
/// dead, which looks from the outside like a placement that moved and a colour that did not.
pub(crate) fn cap_tint(style: &HintStyle, theme: &crate::theme::Theme) -> Color {
    style
        .color
        .or_else(|| style.tone.get_untracked().map(|t| t.resolve(theme)))
        .unwrap_or(theme.hint_color)
}

/// The cap font for a target of `bounds` at the picker's `font`, under `style`. This is only the
/// letter's size: where it goes is [`HintStyle::position`] and [`HintStyle::outside`], whatever the
/// target measures.
fn hint_font(font: f32, style: &HintStyle, bounds: Rectangle) -> f32 {
    // Beside the start or the end of its target — a link's letter above its first character — the
    // letter is the picker's own size: neither the small-target shrink nor the large-target growth
    // applies.
    let at_a_corner = style
        .position()
        .beside()
        .is_some_and(|(_, along)| along != Along::Center);
    if style.outside && at_a_corner {
        return style.size.unwrap_or(font);
    }
    if style.size.is_none() && is_small(bounds, font) {
        // A small target gets a small cap, or the chip is wider than the thing it labels.
        return font * metrics().key_hint.hint_compact_mul;
    }
    style
        .size
        .unwrap_or(font * metrics().key_hint.hint_font_mul)
}

/// **Is this target small enough that its letter is drawn smaller?** An icon button is; a card, a
/// row or a dock is not. In units of the picker's font, so it follows a font-size change. It
/// decides the letter's size only — never where the letter goes.
fn is_small(bounds: Rectangle, font: f32) -> bool {
    let max = (font * metrics().key_hint.hint_compact_max_mul) as f64;
    bounds.size.w > 0.0 && bounds.size.w <= max && bounds.size.h <= max
}

/// The keycap rect for `text` on the target `b`, per `style`, **and the rect the cap is allowed to
/// live in** — what [`fit_into_view`] clamps against.
///
/// Over the target, the cap is just inside the edge or corner its position names, and may live in
/// `b`. Beside it, the cap is outside that edge — placed by the same rule as a tooltip's bubble,
/// flipped to the opposite side when it does not fit in what can be seen (`clip`, else the
/// viewport) — and may live in the target and the cap together, so [`fit_into_view`] never drags
/// it back onto what it captions.
fn keycap_rect(
    b: Rectangle,
    font: f32,
    style: &HintStyle,
    text: &str,
    viewport: Size,
    clip: Option<Rectangle>,
) -> (Rectangle, Rectangle) {
    let size = keycap_size(hint_font(font, style, b), text);
    let space = |s: &crate::style::Space| f64::from(s.resolve(font));
    let offset = (space(&style.offset_x), space(&style.offset_y));
    let moved = |cap: Rectangle| {
        Rectangle::new(Point::new(cap.loc.x + offset.0, cap.loc.y + offset.1), size)
    };
    let position = style.position();
    if let Some((side, along)) = position.beside().filter(|_| style.outside) {
        let room = clip.unwrap_or_else(|| Rectangle::new(Point::new(0.0, 0.0), viewport));
        let gap = space(&metrics().key_hint.hint_adjacent_gap);
        let cap = moved(place_beside_in(b, size, room, gap, side, along));
        return (cap, cap.union(b));
    }
    (moved(inside(b, size, position, font)), b)
}

/// **The cap over the target**, just inside the edge or corner `position` names — the theme's
/// inset from each edge — or in the middle along an axis the position does not pin.
fn inside(b: Rectangle, cap: Size, position: HintPosition, font: f32) -> Rectangle {
    let k = &metrics().key_hint;
    let inset = |s: crate::style::Space| f64::from(s.resolve(font));
    let start_x = b.loc.x + inset(k.left_inset);
    let middle_x = b.loc.x + (b.size.w - cap.w) / 2.0;
    let end_x = b.loc.x + b.size.w - cap.w - inset(k.right_inset);
    let start_y = b.loc.y + inset(k.top_inset);
    let middle_y = b.loc.y + (b.size.h - cap.h) / 2.0;
    let end_y = b.loc.y + b.size.h - cap.h - inset(k.bottom_inset);
    let (x, y) = match position {
        HintPosition::Top => (middle_x, start_y),
        HintPosition::Bottom => (middle_x, end_y),
        HintPosition::Left => (start_x, middle_y),
        HintPosition::Right => (end_x, middle_y),
        HintPosition::Center => (middle_x, middle_y),
        HintPosition::TopLeft => (start_x, start_y),
        HintPosition::TopRight => (end_x, start_y),
        HintPosition::BottomLeft => (start_x, end_y),
        HintPosition::BottomRight => (end_x, end_y),
    };
    Rectangle::new(Point::new(x, y), cap)
}

/// **Keep the cap inside the part of its row you can actually see.**
///
/// A row half past a sidebar's fold keeps its letter — you can see it, so you can aim at it — but
/// the cap is placed relative to the row's *whole* box, so for a row that is nine tenths below the
/// fold that lands on the dock's frame, outside the sidebar entirely. The renderer cannot stop it:
/// the cap is drawn into the overlay band, which starts unclipped so a dropdown can escape a scroll
/// region.
///
/// So it is nudged — never cut — into `permitted ∩ clip`, **the visible part of the area its
/// placement is allowed to use**, not merely into the clip: pushing it anywhere in the viewport
/// would park it over the row above, beside that row's own letter, naming something it does not
/// name.
///
/// `permitted` comes from [`keycap_rect`], which knows where it put the cap: the target box for a
/// cap over it, the target and the cap together for one beside it. Clamping against `bounds` alone
/// would undo that beside-placement.
///
/// `None` when the visible sliver is too small to hold the cap. There is nowhere honest to put it
/// then, so nothing is drawn.
fn fit_into_view(
    cap: Rectangle,
    permitted: Rectangle,
    clip: Option<Rectangle>,
) -> Option<Rectangle> {
    let Some(clip) = clip else {
        return Some(cap);
    };
    let room = permitted.intersection(clip)?;
    if room.size.w < cap.size.w || room.size.h < cap.size.h {
        return None;
    }
    let x = cap
        .loc
        .x
        .clamp(room.loc.x, room.loc.x + room.size.w - cap.size.w);
    let y = cap
        .loc
        .y
        .clamp(room.loc.y, room.loc.y + room.size.h - cap.size.h);
    Some(Rectangle::new(Point::new(x, y), cap.size))
}

/// **Draw `c`'s hint letter, if it is carrying one.** Called by
/// `paint_child` for *every* widget, right after the widget has
/// painted itself — which is what lets any widget be pickable without being wrapped in a
/// [`KeyHint`](super::KeyHint).
///
/// The rules that were learned the hard way, and are the reason this is one function rather than
/// something each widget does:
///
/// - **The viewport is the PAINT context's**, not `BaseFields::viewport`. The latter is written per
///   *tree* by the layout pass, so inside a pane header it is the header's own box — a few dozen
///   pixels tall. Reading it there made every cap beside a button "not fit below", flip above, and
///   get clipped by the pane frame.
/// - **The cap is nudged, never cut.** A row half past a sidebar's fold is still a target — you can
///   see it, so you can aim at it — and its letter is drawn **whole** so it stays readable.
///   Clipping it would make it unreadable, so instead it is moved inside the visible part of its
///   own row — [`fit_into_view`] — and dropped when that part is too small to hold it. What stops a
///   cap for a row nobody can see at all is **candidacy**, one level up:
///   [`hint::collect`](crate::hint) drops a target outside its clipping ancestors, so the letter is
///   never handed out.
/// - **The placement says where the cap may live, not the target box.** [`keycap_rect`] returns the
///   permitted rect beside the cap, because a cap beside its target is placed *outside* it on
///   purpose. Re-deriving that from the bounds is what dragged every icon's caption back on top of
///   the icon.
/// - **Into the OVERLAY band**, so nothing painted after this widget covers its letter. Drawing it
///   inline puts the cap at this widget's position in the paint order and every sibling drawn later
///   sits on top: a top-bar button's letter disappeared under the sidebar frame beside it, and a
///   card's under the next card (same session). `with_overlay` keeps the cap in **this widget's
///   own scene**, nested exactly as deep as the widget is — the property the whole fix rests on,
///   since a plugin's overlay-nested picker then lands above its own content with nothing
///   host-side to teach.
pub(crate) fn paint_hint_label(c: &dyn Component, cx: &mut PaintCx) {
    let base = c.base();
    if !base.visible.get_untracked() || !base.usable() {
        return;
    }
    let Some(text) = base.hint_label.get_untracked() else {
        return;
    };
    if text.is_empty() {
        return;
    }
    let mut style = base.hint_style.clone();
    // **One size and one colour for every letter in the app**, taken from the picker's own tokens
    // rather than from the widget the letter happens to sit on.
    //
    // A size variant scales what a widget draws as its *own content*; a pane is drawn with its own
    // theme, whose accent differs between the active pane and the rest. A letter is neither — it is
    // chrome the framework stamps over a target, and it belongs to the picker. Read from the target
    // instead, an emphasized header button wore a letter a quarter larger than the pane's own, and
    // in a different colour, in the same picker.
    let picker_font = cx.theme().hint_font_size();
    // **Explicit colour, then the declared MEANING, then the picker's own token.** A widget
    // composing itself has no theme at build time, so a tone is the only thing it can say — and it
    // has to be resolved here, before the fallback, or the fallback always wins and the tone is
    // silently dead.
    style.color = Some(cap_tint(&style, cx.theme()));
    // Against its anchor part when it names one, found by the name it gave itself.
    let target = style
        .anchor
        .as_deref()
        .and_then(|name| crate::component::area(c, name))
        .map_or(base.bounds, |part| part.base().bounds);
    let clip = cx.layer_clip(base);
    let (cap, permitted) = keycap_rect(target, picker_font, &style, &text, cx.viewport(), clip);
    let Some(cap) = fit_into_view(cap, permitted, clip) else {
        return;
    };
    let font = hint_font(picker_font, &style, target);
    cx.with_overlay(|cx| {
        paint_keycap(cx, cap, &text, font, style.color, KeycapVariant::Filled);
    });
}

#[cfg(test)]
mod tests {
    use super::{HintPosition, HintStyle, fit_into_view, hint_font, keycap_rect, keycap_size};
    use heca_core::layout::{Point, Rectangle, Size};

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(w, h))
    }

    fn style(position: HintPosition, outside: bool) -> HintStyle {
        let mut style = HintStyle {
            position: heca_reactive::signal(position),
            ..HintStyle::default()
        };
        style.set_outside(outside);
        style
    }

    /// **A move is a space, so it follows the UI font** — the same style, placed under a window
    /// laid out at 16 and then at 20, moves the cap by a step 2 at each, on both axes: what keeps a
    /// dock's letter on its title row through a zoom, with nothing rebuilt.
    #[test]
    fn an_offset_follows_the_ui_font() {
        let step = crate::style::Space::Step(crate::style::Spacing::S2);
        let style = HintStyle {
            offset_x: step,
            offset_y: step,
            ..style(HintPosition::TopRight, false)
        };
        let target = rect(0.0, 0.0, 200.0, 120.0);
        let moved_at = |font: f32| {
            crate::layout::set_laid_out(
                Size::new(400.0, 400.0),
                std::rc::Rc::new(heca_theme::Theme::default().with_root_font(font)),
            );
            let placed = |style: &HintStyle| {
                keycap_rect(target, font, style, "a", Size::new(400.0, 400.0), None)
                    .0
                    .loc
            };
            let (moved, still) = (
                placed(&style),
                placed(&self::style(HintPosition::TopRight, false)),
            );
            (moved.x - still.x, moved.y - still.y)
        };
        assert_eq!(moved_at(16.0), (8.0, 8.0), "two quarters of 16");
        assert_eq!(
            moved_at(20.0),
            (10.0, 10.0),
            "two quarters of 20, zoomed in"
        );
    }

    /// **Over the target, every position is inside the edge or corner it names** — and the middle
    /// of an axis it does not pin.
    #[test]
    fn over_the_target_each_position_sits_inside_its_edge() {
        use HintPosition as P;
        let font = 12.0;
        let b = rect(100.0, 100.0, 200.0, 120.0);
        let place = |position| {
            keycap_rect(
                b,
                font,
                &style(position, false),
                "a",
                Size::new(800.0, 600.0),
                None,
            )
        };
        let mid = |cap: Rectangle| (cap.loc.x + cap.size.w / 2.0, cap.loc.y + cap.size.h / 2.0);
        let (cx, cy) = (200.0, 160.0);
        for position in [
            P::Top,
            P::Bottom,
            P::Left,
            P::Right,
            P::Center,
            P::TopLeft,
            P::TopRight,
            P::BottomLeft,
            P::BottomRight,
        ] {
            let (cap, permitted) = place(position);
            assert!(
                b.contains_rect(cap),
                "{position:?} is over the target: {cap:?}"
            );
            assert_eq!(permitted, b, "{position:?} may only live in the target");
            let (x, y) = mid(cap);
            let left = matches!(position, P::Left | P::TopLeft | P::BottomLeft);
            let right = matches!(position, P::Right | P::TopRight | P::BottomRight);
            let top = matches!(position, P::Top | P::TopLeft | P::TopRight);
            let bottom = matches!(position, P::Bottom | P::BottomLeft | P::BottomRight);
            assert_eq!(x < cx, left, "{position:?} across: {cap:?}");
            assert_eq!(x > cx, right, "{position:?} across: {cap:?}");
            assert_eq!(y < cy, top, "{position:?} down: {cap:?}");
            assert_eq!(y > cy, bottom, "{position:?} down: {cap:?}");
        }
    }

    /// **Nothing clipping it, nothing to do** — the cap stays exactly where its placement put it.
    #[test]
    fn an_unclipped_cap_is_left_where_it_was_placed() {
        let cap = rect(180.0, 10.0, 20.0, 20.0);
        assert_eq!(
            fit_into_view(cap, rect(0.0, 0.0, 200.0, 40.0), None),
            Some(cap)
        );
        // …and so is one whose row is fully inside the clip.
        assert_eq!(
            fit_into_view(
                cap,
                rect(0.0, 0.0, 200.0, 40.0),
                Some(rect(0.0, 0.0, 200.0, 400.0))
            ),
            Some(cap),
        );
    }

    /// **A row nine tenths past the fold keeps its letter, inside the dock**.
    ///
    /// The cap is centred in the row's whole box, which for a row cut to a 25px sliver at the
    /// bottom of a sidebar lands on the dock's frame. It moves up into the sliver instead — and
    /// stays whole, because a cut letter cannot be read.
    #[test]
    fn a_cap_moves_into_the_visible_sliver_of_its_row() {
        let row = rect(0.0, 375.0, 200.0, 40.0); // 25px of it is above the fold at y=400
        let clip = rect(0.0, 0.0, 200.0, 400.0);
        let cap = rect(174.0, 385.0, 20.0, 20.0); // centred in the row: 5px of it hangs out

        let fitted = fit_into_view(cap, row, Some(clip)).expect("25px of row holds a 20px cap");
        assert_eq!(fitted.size, cap.size, "whole, never cut");
        assert!(
            fitted.loc.y + fitted.size.h <= clip.loc.y + clip.size.h,
            "and inside the dock: {fitted:?}",
        );
        assert!(
            fitted.loc.y >= row.loc.y,
            "still within its own row, not the one above"
        );
    }

    /// **Too little of the row left to hold a letter, so none is drawn.** Nudging it any further
    /// would park it over the row above, beside that row's own letter, naming something else.
    #[test]
    fn a_cap_with_no_room_left_is_not_drawn() {
        let row = rect(0.0, 392.0, 200.0, 40.0); // only 8px visible
        let clip = rect(0.0, 0.0, 200.0, 400.0);
        let cap = rect(174.0, 402.0, 20.0, 20.0);
        assert_eq!(fit_into_view(cap, row, Some(clip)), None);
    }

    /// **A button's caption stays below it, never on it**, whatever the button's size.
    ///
    /// The clamp used to pull a caption back into the button's own box — dragging it onto the icon
    /// it captions, 474 times in one session — because it re-derived the permitted area from the
    /// target alone. The placement says where the cap may live, and beside the target that
    /// includes the cap. A 26x25 top-bar button and a 32x32 header one are captioned alike: there
    /// is no size past which the letter jumps on top of the button.
    #[test]
    fn a_caption_below_stays_below_its_target_at_any_size() {
        let font = 13.0;
        let clip = rect(316.0, 40.0, 320.0, 728.0);
        let viewport = Size::new(1400.0, 768.0);
        for button in [
            rect(526.0, 48.0, 26.0, 25.0),
            rect(526.0, 48.0, 32.0, 32.0),
            rect(400.0, 48.0, 120.0, 40.0),
        ] {
            let (cap, permitted) = keycap_rect(
                button,
                font,
                &style(HintPosition::Bottom, true),
                "w",
                viewport,
                Some(clip),
            );
            assert!(
                cap.loc.y >= button.loc.y + button.size.h,
                "placed below the button it captions: {cap:?}",
            );
            let fitted = fit_into_view(cap, permitted, Some(clip)).expect("the caption fits");
            assert_eq!(
                fitted, cap,
                "and the clamp leaves it beside the button, not on it"
            );
        }
    }

    /// **…and goes above only when below would fall out of what can be seen.**
    #[test]
    fn a_caption_with_no_room_below_goes_above() {
        let font = 13.0;
        let button = rect(526.0, 48.0, 26.0, 25.0);
        let clip = rect(316.0, 0.0, 320.0, 80.0); // nothing fits under the button
        let (cap, permitted) = keycap_rect(
            button,
            font,
            &style(HintPosition::Bottom, true),
            "w",
            Size::new(1400.0, 768.0),
            Some(clip),
        );
        assert!(
            cap.loc.y + cap.size.h <= button.loc.y,
            "flipped above the button: {cap:?}",
        );
        let fitted = fit_into_view(cap, permitted, Some(clip)).expect("the caption fits above");
        assert_eq!(fitted, cap, "and the clamp leaves it there");
    }

    /// **Beside the start of a line of text** — a link's letter, `TopLeft` beside it: above its
    /// first character, else below it on the first line of what can be seen. The text itself is
    /// never covered.
    #[test]
    fn a_corner_letter_beside_a_link_sits_above_its_first_character_else_below() {
        let font = 12.0;
        let room = rect(0.0, 0.0, 800.0, 600.0);
        let place = |link: Rectangle| {
            keycap_rect(
                link,
                font,
                &style(HintPosition::TopLeft, true),
                "a",
                Size::new(800.0, 600.0),
                Some(room),
            )
            .0
        };
        let middle = rect(300.0, 120.0, 50.0, 17.0);
        let cap = place(middle);
        assert!(cap.loc.y + cap.size.h <= middle.loc.y, "above: {cap:?}");
        assert_eq!(cap.loc.x, middle.loc.x, "at the first character");

        let first_line = rect(300.0, 0.0, 50.0, 17.0);
        let cap = place(first_line);
        assert!(
            cap.loc.y >= first_line.loc.y + first_line.size.h,
            "below: {cap:?}"
        );
        assert_eq!(cap.loc.x, first_line.loc.x, "still at the first character");
    }

    /// **The size follows the target, the place does not**: a small target's letter is drawn
    /// smaller, a larger one's at the picker's scale, and a letter beside the start of a link at
    /// the picker's own size — while a 26x25 and a 32x32 button are both captioned below
    /// themselves.
    /// A size the widget names wins.
    #[test]
    fn a_letters_size_follows_its_target_and_never_moves_it() {
        let font = 12.0;
        let (small_mul, mul) = {
            let k = &crate::layout::metrics().key_hint;
            (k.hint_compact_mul, k.hint_font_mul)
        };
        let viewport = Size::new(2000.0, 2000.0);
        let small = rect(100.0, 100.0, 26.0, 25.0);
        let large = rect(100.0, 100.0, 32.0, 32.0);
        let below = style(HintPosition::Bottom, true);
        assert_eq!(hint_font(font, &below, small), font * small_mul);
        assert_eq!(hint_font(font, &below, large), font * mul);
        for button in [small, large] {
            let (cap, _) = keycap_rect(button, font, &below, "a", viewport, None);
            assert!(
                cap.loc.y >= button.loc.y + button.size.h,
                "below either: {cap:?}"
            );
        }
        let link = rect(300.0, 120.0, 16.0, 17.0);
        assert_eq!(
            hint_font(font, &style(HintPosition::TopLeft, true), link),
            font,
            "beside a link's start, the picker's own size"
        );
        let named = HintStyle {
            size: Some(20.0),
            ..HintStyle::default()
        };
        assert_eq!(
            hint_font(font, &named, small),
            20.0,
            "a size it names is kept"
        );
        assert_eq!(
            keycap_rect(small, font, &named, "a", viewport, None).0.size,
            keycap_size(20.0, "a")
        );
    }

    /// **A widget whose own default is beside takes its centre without a report** — a default is
    /// not a request, so a button asked for its centre just draws its letter there.
    #[test]
    fn a_widget_beside_by_default_takes_its_centre_without_a_report() {
        let mut button = HintStyle::default();
        button.by_default(HintPosition::Bottom, true);
        let said = crate::testing::defects(|| button.set_position(HintPosition::Center));
        assert!(said.is_empty(), "{said:?}");
        let target = rect(100.0, 100.0, 32.0, 32.0);
        let (cap, _) = keycap_rect(target, 12.0, &button, "a", Size::new(800.0, 600.0), None);
        assert!(
            target.intersection(cap).is_some(),
            "over the button: {cap:?}"
        );
    }

    /// **A centre has no outside**: an author asking for one is told, and the letter is drawn over
    /// the centre.
    #[test]
    fn a_letter_beside_the_centre_is_reported_and_drawn_over_it() {
        let target = rect(100.0, 100.0, 200.0, 120.0);
        let mut centred = HintStyle::default();
        let said = crate::testing::defects(|| {
            centred.set_position(HintPosition::Center);
            centred.set_outside(true);
        });
        assert_eq!(said.len(), 1, "{said:?}");
        let (cap, _) = keycap_rect(target, 12.0, &centred, "a", Size::new(800.0, 600.0), None);
        assert!(target.contains_rect(cap), "over the target: {cap:?}");
        assert_eq!(
            (cap.loc.x + cap.size.w / 2.0, cap.loc.y + cap.size.h / 2.0),
            (200.0, 160.0),
            "in its middle",
        );
    }
}

#[cfg(test)]
mod keycap_tint {
    use super::*;
    use crate::Tone;
    use crate::builders::HintExt as _;
    use crate::widgets::Surface;

    fn style_of(w: impl Component) -> HintStyle {
        w.base().hint_style.clone()
    }

    /// **A declared MEANING colours the cap** — the one thing a widget composing itself can say,
    /// since it has no theme at build time to take a literal from.
    ///
    /// It was dead on arrival once: the picker's own fallback ran first, so `color` was always
    /// `Some` by the time the tone was consulted. From the outside that looked like a placement
    /// that moved and a colour that did not.
    #[test]
    fn a_tone_decides_the_cap_when_no_colour_was_named() {
        let theme = crate::theme::Theme::default();
        let muted = style_of(Surface::new().hint_tone(Tone::Muted));
        assert_eq!(cap_tint(&muted, &theme), theme.colors.muted);
        assert_ne!(
            cap_tint(&muted, &theme),
            cap_tint(&style_of(Surface::new()), &theme),
            "a tone has to change something",
        );
    }

    /// **An explicit colour still wins**, so the app's per-kind tints are untouched.
    #[test]
    fn a_named_colour_outranks_a_tone() {
        let theme = crate::theme::Theme::default();
        let red = crate::Color::new(255, 0, 0, 255);
        let both = style_of(Surface::new().hint_tone(Tone::Muted).hint_color(red));
        assert_eq!(cap_tint(&both, &theme), red);
    }

    /// …and with neither, the picker's own token, exactly as before any of this.
    #[test]
    fn nothing_named_is_the_pickers_own_colour() {
        let theme = crate::theme::Theme::default();
        assert_eq!(
            cap_tint(&style_of(Surface::new()), &theme),
            theme.hint_color
        );
    }
}
