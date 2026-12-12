//! The panel of a [`Dialog`](super::Dialog): the padded box holding its title, body and actions.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Dialog, PRIMARY_AREA};
use crate::component::{Base, Component, Event, Handled, WidgetIntent};
use crate::style::Length;

/// **The dialog's panel** — a padded box holding the title, body and action areas, sized as the
/// caller asked (`panel_size`, `panel_max_width`) or, by default, from a `22em` baseline up to the
/// theme's readable width (`[dialog] max_width_em`). The overlay around it keeps it inside the
/// window. Enter, when nothing focused took it, presses the primary (first) action.
pub(super) struct DialogPanel {
    base: Base,
    /// The caller's style, shared with the dialog, and the copy last laid out.
    authored: Rc<RefCell<crate::style::Style>>,
    applied: Option<crate::style::Style>,
    /// The action Enter presses, by its key — the one the dialog named; unnamed, the first declared.
    primary: Rc<RefCell<Option<String>>>,
}

impl DialogPanel {
    pub(super) fn new(
        layout: impl crate::builders::IntoComponent,
        authored: Rc<RefCell<crate::style::Style>>,
        primary: Rc<RefCell<Option<String>>>,
    ) -> Self {
        Self {
            base: Base::container().child(layout.into_component()),
            authored,
            applied: None,
            primary,
        }
    }

    /// The panel's style: the caller's, with a dialog's defaults where the caller said nothing —
    /// a `22em` baseline for a content-sized panel, and the theme's readable width as its ceiling.
    fn styled(&self) -> crate::style::Style {
        let mut style = *self.authored.borrow();
        // The size variant reaches the panel by inheritance, from the dialog (its `LayoutExt::size`).
        style.layout.size = self.base.style.layout.size;
        style.layout.size_explicit = self.base.style.layout.size_explicit;
        if style.layout.width == Length::Auto && style.layout.min_width.is_none() {
            style.layout.min_width = Some(Dialog::BASELINE_WIDTH);
        }
        style
            .layout
            .max_width
            .get_or_insert(Length::Em(self.base.dialog_style.max_width_em));
        style.layout.max_height.get_or_insert(Length::Percent(1.0));
        style
    }

    /// **Press the primary action** — the one the dialog named, or else the control in its
    /// primary part.
    fn activate_primary(&mut self) -> bool {
        let named = self.primary.borrow().clone();
        let by_name = named.and_then(|name| {
            crate::component::path_where(self, &|base: &Base| base.answers_to(&name))
        });
        let path = by_name.or_else(|| {
            let part = crate::component::path_where(self, &|base: &Base| {
                base.grid_area.as_deref() == Some(PRIMARY_AREA)
            })?;
            let node = crate::component::node_at(self, &part)?;
            let inside = crate::component::path_where(node, &|base: &Base| base.activatable)?;
            Some([part, inside].concat())
        });
        path.is_some_and(|path| crate::component::click(self, &path) == Handled::Yes)
    }
}

impl Component for DialogPanel {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Take the caller's style when it changed — only then, so the overlay's narrowing to the
    /// window stays in place between layouts.
    fn remeasure(&mut self) {
        let styled = self.styled();
        if self.applied != Some(styled) {
            self.applied = Some(styled);
            self.base.style = crate::style::Style {
                visual: self.base.style.visual,
                ..styled
            };
        }
    }

    /// **Enter that nothing focused took presses the primary action**, as clicking it would.
    fn on_event(&mut self, ev: &Event) -> Handled {
        match ev {
            Event::Widget(WidgetIntent::Activate) if self.activate_primary() => Handled::Yes,
            _ => Handled::No,
        }
    }
}
