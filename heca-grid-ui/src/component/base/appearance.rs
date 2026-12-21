//! The widget's outline, colours, typography and visual state.

use super::*;

impl Base {
    /// **How far its outlines reach past its box**, in whole logical pixels — what its
    /// [`outline`](crate::component::BaseFields::outline) draws outside the box (a selection edge,
    /// a ring), taking no layout space, like a CSS `outline`. The glow and the focus ring are not
    /// counted.
    pub fn outline_reach(&self, theme: &heca_theme::Theme) -> f32 {
        self.outline.reach(theme, self)
    }

    /// **The width of its own border**, in whole logical pixels — CSS `border`: drawn inside its
    /// box and part of it, so the layout lays what it holds out inside it
    /// ([`Outline::border`](crate::component::Outline::border)).
    pub fn border_width(&self, theme: &heca_theme::Theme) -> f32 {
        self.outline.border(theme, self)
    }

    /// **Draws `outline` round its box** — what a widget declares in its constructor.
    ///
    /// ```ignore
    /// let base = Base::new().outline(Outline::of(Edge::Theme));
    /// ```
    pub fn outline(mut self, outline: crate::component::Outline) -> Self {
        self.outline = outline;
        self
    }

    /// **The corner this widget declares** (CSS `border-radius`) — what its constructor says, the
    /// way [`outline`](crate::component::BaseFields::outline) says what it draws; a caller's
    /// [`StyleExt::radius`](crate::builders::StyleExt::radius) replaces it. Read back as pixels by
    /// [`corner`](Self::corner).
    ///
    /// ```ignore
    /// let base = Base::new().outline(Outline::of(Edge::Theme)).radius(RadiusToken::CONTROL);
    /// ```
    pub fn radius(mut self, radius: impl Into<heca_theme::RadiusToken>) -> Self {
        self.style.visual.radius = radius.into();
        self
    }

    /// **How strong its press flash is drawn** — a reading of the theme, so a reload re-weighs a
    /// widget already on screen; `None` draws no flash, for a widget that shows its press its own
    /// way ([`press_amount`](Self::press_amount)). Unset, a control flashes at the theme's
    /// `[widgets.control] flash`. The framework lights, fades and draws it.
    ///
    /// ```ignore
    /// let base = Base::new().press_strength(Some(|theme| theme.colors.widgets.toast.flash));
    /// ```
    pub fn press_strength(mut self, strength: Option<PressStrength>) -> Self {
        self.press_strength = strength;
        self
    }

    /// **Whether it is drawn dimmed while disabled** — the form controls' look, the browser's own
    /// `:disabled` style for a control. Off unless declared; the framework draws it over the widget
    /// and what it holds, with its corner.
    ///
    /// ```ignore
    /// let base = Base::new().radius(RadiusToken::CONTROL).dims_when_disabled(true);
    /// ```
    pub fn dims_when_disabled(mut self, dims: bool) -> Self {
        self.dims_when_disabled = dims;
        self
    }

    /// **The tone of its focus ring** — CSS `outline-color`: the tone shifted for contrast, so the
    /// ring matches what it surrounds (a destructive button rings in danger). `None` takes the
    /// theme's ring.
    ///
    /// ```ignore
    /// let base = Base::new().focus_ring_tone(Some(Tone::Danger));
    /// ```
    pub fn focus_ring_tone(mut self, tone: Option<crate::Tone>) -> Self {
        self.focus_ring_tone = tone;
        self
    }

    /// **How lit its press flash is now**, `0.0` to `1.0` — for a widget that shows its press its
    /// own way (a link's text, a chip's colours) and declares no flash of its own.
    pub fn press_amount(&self) -> f32 {
        crate::flash::press_amount(self, crate::layout::metrics().theme())
    }

    /// **Declare the weight of its text** — fixed or followed; the layout pass resolves it and
    /// hands it to every text inside that declares none (CSS `font-weight`). A change lays it out
    /// again, because bold text is wider.
    pub(crate) fn declare_font_weight(
        &mut self,
        weight: crate::builders::LiveValue<crate::style::FontWeight>,
    ) {
        if weight.changes() {
            let watched = weight.clone();
            self.relayout_on(move || {
                watched.now();
            });
        }
        self.weight_value = Some(weight);
    }

    /// **Where this element's text colour is held**
    /// ([`content_tone`](crate::builders::ToneExt::content_tone)) —
    /// made in the widget's scope the first time it is set, and drawing the widget again whenever
    /// it changes.
    pub(crate) fn content_tone_target(&mut self) -> Signal<Option<crate::Tone>> {
        if let Some(held) = self.content_tone {
            return held;
        }
        let held = heca_reactive::with_scope(self.scope, || heca_reactive::signal(None));
        self.repaint_on(held);
        self.content_tone = Some(held);
        held
    }

    /// **Hovered and enabled** — CSS `:hover:enabled`, the state a control lights in. One value per
    /// widget, made the first time it is asked for and followed wherever it is read.
    pub fn hover_lit(&self) -> heca_reactive::Memo<bool> {
        *self.hover_lit.get_or_init(|| {
            let (hovered, disabled) = (self.pointer.hovered, self.disabled);
            heca_reactive::with_scope(self.scope, || {
                heca_reactive::create_memo(move |_| hovered.get() && !disabled.get())
            })
        })
    }

    /// **The pixels of a measure for this widget** — at its own font and its own size variant, the
    /// way the layout reads its padding: a theme measure written per size (`[widgets.tabs]
    /// underline_height = { small = "thin", normal = "medium" }`) gives this size's step, an `em`
    /// is a share of this font. For what paint draws that the layout does not place.
    ///
    /// ```ignore
    /// let thickness = self.base.resolve(BorderToken::Theme(measure!(widgets.tabs.underline_height)));
    /// ```
    pub fn resolve<S: heca_theme::Scale>(&self, token: heca_theme::Token<S>) -> f32 {
        use crate::style::SpaceExt as _;
        token.resolve_at(self.font, self.style.layout.size)
    }

    /// **Its corner, in pixels** — its declared [`radius`](crate::style::Visual::radius) resolved
    /// against the theme and held to half its box, so `full` is a pill whatever its size. The one
    /// place a corner becomes pixels: its frame, its cut, its flash, its dim and its focus ring all
    /// read it.
    pub fn corner(&self, theme: &crate::theme::Theme) -> f32 {
        self.corner_at(theme, self.bounds.size)
    }

    /// **Its declared corner, on a box of `size` inside it** — the same reading as
    /// [`corner`](Self::corner), held to half of that box: a part it draws in its own shape (a
    /// toggle's knob in its track) rounds as it does.
    ///
    /// ```ignore
    /// let knob_corner = self.base.corner_at(cx.theme(), knob.size);
    /// ```
    pub fn corner_at(&self, theme: &crate::theme::Theme, size: heca_core::layout::Size) -> f32 {
        let half = (size.w.min(size.h) / 2.0) as f32;
        self.style
            .visual
            .radius
            .resolve_in(self.font, &theme.colors)
            .min(half.max(0.0))
    }
}
