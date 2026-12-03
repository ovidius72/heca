//! [`Card`] — a surface preset: a padded column with a title header, ready for
//! body content via `.child(...)`. Demonstrates composing a reusable component
//! from [`Surface`](super::Surface) conventions + [`Label`].

use crate::builders::{LayoutExt, Parent, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::style::Direction;
use crate::widgets::Label;

/// A titled, padded surface card.
pub struct Card {
    base: Base,
}

impl Card {
    /// A card with a `title` header label. Add body content with `.child(...)`.
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    pub fn new(title: impl crate::builders::IntoLive<String>) -> Self {
        let mut base = Base::new().outline(Outline::of(Edge::ThemeWhenStyled));
        base.style.layout.direction = Direction::Column;
        base.style.layout.padding =
            crate::style::Space::theme(crate::measure!(widgets.card.padding));
        base.style.layout.gap = crate::style::Space::theme(crate::measure!(widgets.card.gap));
        let title = Label::new(title).font_size(crate::style::TextToken::theme(crate::measure!(
            widgets.card.title_size
        )));
        Self {
            base: base.child(crate::WidgetModel::new(title)),
        }
    }
}

impl Component for Card {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Paint the surface chrome with the **theme** corner radius + border width
    /// (so the global radius/border settings reach cards too), then children.
    fn paint(&self, cx: &mut PaintCx) {
        let radius = cx.theme().border_radius();
        let s = &self.base.style;
        // Keep the styled border colour, at the theme's width.
        let border = s
            .visual
            .border
            .and_then(|b| cx.edge(&self.base, Edge::ThemeWhenStyled, b.color));
        let fill = s.visual.fill_in(cx.theme());
        if fill.is_some() || border.is_some() || s.visual.glow.is_some() {
            cx.rect(
                self.base.bounds,
                fill.unwrap_or(Color::TRANSPARENT),
                border,
                radius,
                s.visual.glow,
            );
        }
    }
}

impl LayoutExt for Card {}
impl StyleExt for Card {}
impl Parent for Card {}
