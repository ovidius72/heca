//! [`Panel`] — a titled section container: an optional header label over body content.
//!
//! The difference from [`Card`](super::Card) is presentation, not structure. A `Card` is a *card*:
//! padded 18, framed with the theme border and radius, meant to stand apart from what surrounds it.
//! A `Panel` is a *section of a region* — a plugin's slice of a sidebar, say — so it is quiet by
//! default: no frame of its own, lighter padding, and a header that reads as a heading rather than
//! a card title. Give it a fill or a border through [`StyleExt`] when it should stand out.
//!
//! The title is a real [`Label`] child, like every other piece of widget content. It is created up
//! front and **hidden until a title is set**, so `title` can be applied before or after children
//! without inserting into the child list at a surprising position — properties are
//! order-independent, and a widget whose setters depend on ordering is the bug.

use crate::builders::{LayoutExt, Parent, PresenceExt, StyleExt};
use crate::component::{Base, Component};
use crate::style::Direction;
use crate::widgets::{Label, Separator};
use heca_reactive::{Signal, SignalUpdate, SignalWith};

/// A titled section container.
pub struct Panel {
    base: Base,
    /// The header label's own text signal, kept so [`title`](Panel::title) drives the live label
    /// rather than rebuilding it — and so a host can retitle a mounted panel with no rebuild at all.
    title: Signal<String>,
}

#[heca_grid_ui_macros::props]
impl Panel {
    /// An untitled panel. Add content with `.child(...)`; add a heading with
    /// [`title`](Panel::title).
    pub fn new() -> Self {
        let mut base = Base::new();
        base.style.layout.direction = Direction::Column;
        base.style.layout.padding =
            crate::style::Space::theme(crate::measure!(widgets.panel.padding));
        base.style.layout.gap = crate::style::Space::theme(crate::measure!(widgets.panel.gap));
        // The header and its rule exist from the start and follow the title: out of the layout
        // while it is empty, so an untitled panel draws neither — no blank line, no bare rule —
        // and setting a title never splices children in at the front after content is attached.
        let header = Label::new(String::new())
            .font_size(crate::style::TextToken::theme(crate::measure!(
                widgets.panel.title_size
            )))
            .font_weight(crate::style::FontWeight::Bold);
        let title = header.text_signal();
        let untitled = move || title.with(String::is_empty);
        // The rule under the heading is what makes the title read as a header band rather than
        // the first line of the content. It takes the theme's border colour, like every other
        // separator, so it follows a theme change without the panel knowing anything about it.
        let base = base.child([
            crate::WidgetModel::new(header.hidden(untitled)),
            crate::WidgetModel::new(Separator::horizontal().hidden(untitled)),
        ]);
        Self { base, title }
    }

    /// A panel with a heading. The same as `Panel::new().title(t)`.
    pub fn titled(title: impl Into<String>) -> Self {
        Self::new().title(title)
    }

    /// Set the heading. An empty title hides the header rather than leaving a blank line.
    #[heca_grid_ui_macros::prop]
    pub fn title(self, title: impl Into<String>) -> Self {
        self.title.set(title.into());
        self
    }

    /// The heading's text signal — set it to retitle a mounted panel in place.
    pub fn title_signal(&self) -> Signal<String> {
        self.title
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for Panel {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl LayoutExt for Panel {}
impl StyleExt for Panel {}
impl Parent for Panel {}
