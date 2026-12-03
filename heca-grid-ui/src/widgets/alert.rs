//! [`Alert`] — a callout surface with a colored left bar, a title, and optional
//! body text, themed by an [`AlertVariant`]. A display widget (no input). Title
//! and body are laid out manually (no children) as single lines.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::font::MONO_LINE_RATIO;
use crate::layout::metrics;
use crate::scene::{Glow, TextAlign, TextStyle};
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, signal};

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
    title: Signal<String>,
    body: Option<String>,
    variant: AlertVariant,
}

#[heca_grid_ui_macros::props]
impl Alert {
    /// A new info alert with `title`. Add body text with [`body`](Alert::body).
    pub fn new(title: impl Into<String>) -> Self {
        let base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL);
        let mut alert = Self {
            base,
            title: signal(title.into()),
            body: None,
            variant: AlertVariant::Info,
        };
        alert.remeasure();
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        alert.width(Length::theme(crate::measure!(widgets.alert.default_width)))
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
    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Set the body text (shown on a second line).
    #[heca_grid_ui_macros::prop]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self.remeasure();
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

    /// Height = padding + title line + optional body line, from the resolved font.
    fn remeasure(&mut self) {
        let title_h = self.base.font as f64 * MONO_LINE_RATIO as f64;
        let body_h = if self.body.is_some() {
            f64::from(metrics().alert.gap.resolve(self.base.font))
                + f64::from(metrics().alert.body_size.resolve(self.base.font))
                    * MONO_LINE_RATIO as f64
        } else {
            0.0
        };
        self.base.style.layout.height = Length::Px(
            (2.0 * f64::from(metrics().alert.padding.resolve(self.base.font)) + title_h + body_h)
                as f32,
        );
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let (foreground, muted, radius, tag_fill) = {
            let t = cx.theme();
            (
                t.colors.foreground,
                t.colors.muted,
                self.base.corner(t),
                t.colors.interaction.tag_fill,
            )
        };
        let title_fs = self.base.font;
        let body_fs = metrics().alert.body_size.resolve(self.base.font);
        let color = match self.variant {
            AlertVariant::Info => cx.theme().colors.accent,
            AlertVariant::Success => cx.theme().colors.success,
            AlertVariant::Warning => cx.theme().colors.warning,
            AlertVariant::Danger => cx.theme().colors.danger,
        };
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

        // Title (variant-colored, bold) then optional body (muted).
        let text_x = b.loc.x
            + f64::from(metrics().alert.bar_width.resolve(self.base.font))
            + f64::from(metrics().alert.padding.resolve(self.base.font));
        let text_w = (b.size.w
            - f64::from(metrics().alert.bar_width.resolve(self.base.font))
            - 2.0 * f64::from(metrics().alert.padding.resolve(self.base.font)))
        .max(0.0);
        let title_h = title_fs as f64 * MONO_LINE_RATIO as f64;
        cx.text(
            Rectangle::new(
                Point::new(
                    text_x,
                    b.loc.y + f64::from(metrics().alert.padding.resolve(self.base.font)),
                ),
                Size::new(text_w, title_h),
            ),
            &self.title.get_untracked(),
            color,
            title_fs,
            TextAlign::Start,
            TextStyle::BOLD,
        );
        if let Some(body) = &self.body {
            let body_h = body_fs as f64 * MONO_LINE_RATIO as f64;
            cx.text(
                Rectangle::new(
                    Point::new(
                        text_x,
                        b.loc.y
                            + f64::from(metrics().alert.padding.resolve(self.base.font))
                            + title_h
                            + f64::from(metrics().alert.gap.resolve(self.base.font)),
                    ),
                    Size::new(text_w, body_h),
                ),
                body,
                foreground.lerp(muted, metrics().alert.text_mix),
                body_fs,
                TextAlign::Start,
                TextStyle::REGULAR,
            );
        }
    }
}

impl LayoutExt for Alert {}
