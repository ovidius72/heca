//! **The hue a widget reads in**, for itself and what it holds.

use super::layout::LayoutTarget;
use crate::color::Color;
use crate::component::Component;

/// **The hue a widget reads in** — its accent, and the colour of the text inside it.
///
/// A child handed over as a [`WidgetModel`](crate::WidgetModel) takes them too:
/// `body.content_tone(Tone::Muted)`.
pub trait ToneExt: LayoutTarget + Sized {
    /// Declare how children without their own style inherit ink, accent and glow. The
    /// resolver reads the current theme and widget state at paint, without drawing children.
    /// A later declaration replaces the earlier one.
    ///
    /// ```
    /// use heca_grid_ui::{Flex, Label, Parent, ToneExt, component::ContentStyle};
    /// let group = Flex::column()
    ///     .content_style(|_, cx| ContentStyle::new().color(cx.theme().colors.success))
    ///     .child(Label::new("Ready"));
    /// ```
    fn content_style(
        mut self,
        style: impl Fn(&crate::Base, &crate::PaintCx) -> crate::component::ContentStyle + 'static,
    ) -> Self {
        self.layout_target().base_mut().declare_content_style(style);
        self
    }

    /// **Override the accent — for this widget and everything inside it.**
    ///
    /// ```ignore
    /// Surface::new().accent(Tone::Danger)          // this card is a danger card
    ///     .child(Button::from("Delete"))            // …and this follows, without being told
    /// ```
    ///
    /// **A colour or a meaning.** A [`Tone`](crate::Tone) names the theme's colour for a meaning
    /// and is resolved when the widget is drawn, so it follows a theme reload — the way to say
    /// "the theme's red" from a widget built before any theme exists. A colour is that colour,
    /// fixed or live.
    ///
    /// **The theme is always first.** Set nothing and every widget reads the theme's accent, which
    /// is what almost everything should do. The order is: **this widget's own → the nearest
    /// ancestor that set one → the theme.** So this is an override on top of the theme, exactly
    /// like [`fill`](super::StyleExt::background), [`border`](super::StyleExt::border) and
    /// [`glow`](super::StyleExt::glow) — not a second source of colour.
    ///
    /// **What it reaches**: a control's own chrome — focus rings, hover and press fills, selected
    /// washes, scrollbar thumbs, a caret. Everything that would otherwise be the theme accent.
    ///
    /// ⚠️ **It does NOT redefine a declared meaning.** `Badge::accent`, `Alert::info`,
    /// `ToastSeverity::Info` and a destructive `Button` keep the colour their variant *names* —
    /// what the author said the thing IS, which a container does not get to restyle. A `Delete`
    /// inside a warning-toned panel is still a `Delete`.
    ///
    /// ⚠️ **Two different things are spelled `accent` on a [`Badge`](crate::widgets::Badge) and a
    /// [`BadgeButton`](crate::widgets::BadgeButton)**: `Badge::accent("3")` *constructs* the
    /// accent-coloured variant, while `.accent(colour)` overrides the hue. The first is a
    /// meaning, the second is a value; the compiler tells them apart by their arguments, and a
    /// reader has only this note.
    ///
    /// ⚠️ **A literal colour does not follow a theme reload**, the same trade every other colour
    /// override makes: name a [`Tone`](crate::Tone) for the theme's colour. A `Signal<Color>`, memo
    /// or closure supplies a live accent.
    /// Changing it repaints the subtree without layout; a later declaration replaces its source.
    ///
    /// **Why it exists.** A subtree that needed its own accent used to get one by being painted
    /// under a *copy of the theme* with the accent swapped. That forces a separate paint call per
    /// subtree, and is therefore what stopped any container from painting its own children — the
    /// reason a column could not own the panes inside it. The hue is inherited now, so painting is
    /// one walk for everything.
    ///
    /// Read back with [`PaintCx::accent`](crate::component::PaintCx::accent), which applies the
    /// whole order above. Applied to the subtree by `paint_child`, so nothing opts in.
    fn accent<M>(mut self, accent: impl IntoAccent<M>) -> Self {
        let base = self.layout_target().base_mut();
        // Written, fixed, live or by meaning: on a `View`, it replaces its root's own accent. One
        // property in two slots, so writing one clears the other.
        base.style.author(&[
            crate::style::StyleField::Accent,
            crate::style::StyleField::AccentTone,
        ]);
        sealed::WritesAccent::write_accent(accent, base);
        self
    }

    /// **The colour of the text inside, by meaning** — CSS `color`, inherited.
    ///
    /// ```ignore
    /// Flex::column().content_tone(Tone::Danger).child(Label::new("This cannot be undone."))
    /// ```
    ///
    /// Every text or glyph inside without a colour of its own follows it; a control that colours
    /// its own content keeps it. See [`Base`](crate::Base)'s `content_tone`.
    ///
    /// Takes a tone or an `Option` of one: `None` keeps the surrounding content colour, so a part
    /// whose tone may be missing (a status with none configured) is written in one line. **The tone
    /// may change** — a `Signal<Option<Tone>>`, a `Memo` or a function reading signals is followed
    /// in place, nothing rebuilt:
    ///
    /// ```ignore
    /// Flex::row().content_tone(move || status.get().tone)
    /// ```
    fn content_tone(mut self, tone: impl super::IntoLive<Option<crate::Tone>>) -> Self {
        let base = self.layout_target().base_mut();
        // Set again, the last value wins: `show_in` replaces what it followed there.
        let held = base.content_tone_target();
        tone.into_live().show_in(held, base);
        self
    }
}

impl<T: Component + Sized> ToneExt for T {}

/// **What [`accent`](ToneExt::accent) takes**: a colour — fixed, a `Signal`, a `Memo` or a function
/// — or a [`Tone`](crate::Tone), the theme's colour for a meaning, resolved when drawn. Sealed:
/// those are the only things it takes, and [`accent`](ToneExt::accent) the only way it writes.
pub trait IntoAccent<M>: sealed::WritesAccent<M> {}

impl<T: sealed::WritesAccent<M>, M> IntoAccent<M> for T {}

mod sealed {
    /// How each kind of accent is written on a widget — private, so nothing else writes one.
    pub trait WritesAccent<M> {
        fn write_accent(self, base: &mut crate::Base);
    }
}

/// The key a live accent repaints under.
#[derive(PartialEq)]
struct LiveAccent;

impl<T: super::IntoLive<Color, S>, S> sealed::WritesAccent<(S,)> for T {
    fn write_accent(self, base: &mut crate::Base) {
        let value = self.into_live();
        base.style.visual.accent_tone = None;
        if value.changes() {
            let watched = value.clone();
            base.repaint_on_as(LiveAccent, move || {
                watched.now();
            });
            base.style.visual.accent = None;
            base.live_accent = Some(value);
        } else {
            base.unfollow(&LiveAccent);
            base.live_accent = None;
            base.style.visual.accent = Some(value.now_untracked());
        }
    }
}

impl sealed::WritesAccent<crate::Tone> for crate::Tone {
    fn write_accent(self, base: &mut crate::Base) {
        base.unfollow(&LiveAccent);
        base.live_accent = None;
        base.style.visual.accent = None;
        base.style.visual.accent_tone = Some(self);
    }
}

impl ToneExt for crate::WidgetModel {}

#[cfg(test)]
mod tests {
    use super::ToneExt as _;
    use crate::component::{Component, FrameWalk};
    use crate::widgets::Flex;
    use heca_reactive::{SignalUpdate, signal};

    /// **A tone that changes draws the widget again the moment it changes** — no frame step is
    /// needed to notice it — and at rest a step reads nothing and redraws nothing.
    #[test]
    fn a_changing_tone_repaints_without_a_step() {
        let frames = crate::testing::Frames::count();
        let tone = signal(None);
        let mut row = Flex::row().content_tone(tone);
        crate::layout::LayoutEngine::new()
            .compute(&mut row, heca_core::layout::Size::new(100.0, 20.0));
        row.tick(0.0);
        row.base().clear_needs_paint();
        frames.served();

        tone.set(Some(crate::Tone::Danger));
        assert!(
            row.base().needs_paint(),
            "the change itself asks for the paint"
        );
        assert_eq!(frames.asked(), 1, "and for the frame that shows it");

        row.base().clear_needs_paint();
        assert!(!row.tick(0.1), "at rest nothing moves");
        assert!(!row.base().needs_paint(), "and a step redraws nothing");
    }
}
