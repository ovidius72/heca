//! [`Alert`] — a callout surface with a colored left bar, a title, and optional
//! body text, themed by an [`AlertVariant`]. Two labels size the callout; its own paint
//! draws only the surface and accent bar.

use crate::builders::{LayoutExt, Parent, PresenceExt, ToneExt};
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{FontWeight, Length, Space, TextToken};
use crate::widgets::{Flex, Label};
use heca_core::layout::{Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith, signal};

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// Visual variant of an [`Alert`], mapped to theme tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum AlertVariant {
    /// Informational (accent).
    #[default]
    Info,
    /// Success (positive).
    Success,
    /// Warning.
    Warning,
    /// Danger (error).
    Danger,
}

/// A callout surface with a title and optional body.
pub struct Alert {
    base: Base,
    body: Signal<Option<String>>,
    tone: Signal<crate::Tone>,
}

#[heca_grid_ui_macros::props]
impl Alert {
    /// A new info alert with `title`. Add body text with [`body`](Alert::body).
    pub fn new(title: impl Into<String>) -> Self {
        let base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL);
        let body = signal(None::<String>);
        let tone = signal(crate::Tone::Accent);
        let lines = Flex::column()
            .padding(Space::theme(crate::measure!(widgets.alert.padding)))
            .margin_left(Length::theme(crate::measure!(widgets.alert.bar_width)))
            .gap(Space::theme(crate::measure!(widgets.alert.gap)))
            .child(
                Label::new(title.into())
                    .font_weight(FontWeight::Bold)
                    .content_tone(move || Some(tone.get())),
            )
            .child(
                Flex::column()
                    .hidden(move || body.with(Option::is_none))
                    .content_style(|_, cx| {
                        let colors = &cx.theme().colors;
                        crate::component::ContentStyle::new().color(
                            colors
                                .foreground
                                .lerp(colors.muted, metrics().alert.text_mix),
                        )
                    })
                    .child(
                        Label::new(move || body.get().unwrap_or_default())
                            .font_size(TextToken::theme(crate::measure!(widgets.alert.body_size))),
                    ),
            );
        Self {
            base: base.child(lines),
            body,
            tone,
        }
        .direction(crate::style::Direction::Column)
        .width(Length::theme(crate::measure!(widgets.alert.default_width)))
    }

    /// Convenience constructors, one per variant.
    pub fn info(title: impl Into<String>) -> Self {
        Self::new(title)
    }
    pub fn success(title: impl Into<String>) -> Self {
        Self::new(title).variant(AlertVariant::Success)
    }
    pub fn warning(title: impl Into<String>) -> Self {
        Self::new(title).variant(AlertVariant::Warning)
    }
    pub fn danger(title: impl Into<String>) -> Self {
        Self::new(title).variant(AlertVariant::Danger)
    }

    /// Set the variant.
    #[heca_grid_ui_macros::prop]
    pub fn variant(self, variant: AlertVariant) -> Self {
        self.tone.set(match variant {
            AlertVariant::Info => crate::Tone::Accent,
            AlertVariant::Success => crate::Tone::Success,
            AlertVariant::Warning => crate::Tone::Warning,
            AlertVariant::Danger => crate::Tone::Danger,
        });
        self
    }

    /// Set the body text (shown on a second line).
    #[heca_grid_ui_macros::prop]
    pub fn body(self, body: impl Into<String>) -> Self {
        self.body.set(Some(body.into()));
        self
    }
}

impl Component for Alert {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let (radius, tag_fill) = {
            let t = cx.theme();
            (self.base.corner(t), t.colors.interaction.tag_fill)
        };
        let color = self.tone.get_untracked().resolve(cx.theme());
        let b = self.base.bounds;

        // Surface: dark fill tinted by the variant, bordered (theme-width; gone
        // when borders are off). Theme rest glow toned to the variant, so the
        // alert honors the `glow_size` setting at rest like every surface.
        let border = cx.edge(&self.base, Edge::Theme, color);
        let glow = cx
            .rest_glow(metrics().alert.glow_radius.resolve(self.base.font) * metrics().alert.glow)
            .map(|g| Glow { color, ..g });
        cx.rect(b, color.with_alpha(tag_fill), border, radius, glow);
        // Colored left accent bar.
        cx.rect(
            Rectangle::new(
                b.loc,
                Size::new(
                    f64::from(metrics().alert.bar_width.resolve(self.base.font)),
                    b.size.h,
                ),
            ),
            color,
            None,
            0.0,
            None,
        );
    }
}
