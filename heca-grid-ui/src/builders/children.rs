//! **What a container holds**: one child or many through one builder, and a context menu as a
//! value or a way to make one.

use crate::component::Component;

/// Anything that can be a child: a concrete native component or an owned runtime tree.
///
/// Ordinary child and factory builders perform this conversion internally. Authors use the
/// same builder for a widget and a [`WidgetModel`](crate::WidgetModel), without storage casts.
pub trait IntoComponent {
    /// The owned subtree.
    fn into_component(self) -> crate::WidgetModel;
}

impl<C: Component> IntoComponent for C {
    fn into_component(self) -> crate::WidgetModel {
        self.into()
    }
}

impl IntoComponent for crate::WidgetModel {
    /// An existing model passes through without an additional allocation.
    fn into_component(self) -> crate::WidgetModel {
        self
    }
}

/// **One child or many, through one builder.**
///
/// A widget, an optional widget, an opaque subtree, or a `Vec`/array of either. It exists so that every place
/// that takes children takes them in whichever shape the caller happens to hold — `.child(row)` and
/// `.child(rows)` are the same door, and nobody has to find out that a plural spelling exists.
///
/// This replaced a `child` / `children` pair. Two names for one idea is the shape this codebase
/// treats as a defect: the tests exercise one, the caller reaches for whichever name they saw
/// first, and the two drift.
pub trait IntoChildren: Sized {
    /// The owned subtrees.
    fn into_children(self) -> Vec<crate::WidgetModel>;

    /// Own the declaration until a layout view has rendered its container.
    /// A live list defers binding so its effects belong to the actual container.
    #[doc(hidden)]
    fn deferred(self) -> impl IntoChildren + 'static {
        self.into_children()
    }

    /// **Put them in `base`** — what [`Parent::child`] does. A fixed set is appended; a list that
    /// follows a value ([`BoundChildren`](super::BoundChildren)) is kept in step with it.
    fn attach(self, base: &mut crate::component::Base) {
        base.children.extend(self.into_children());
    }
}

impl<C: IntoComponent> IntoChildren for C {
    fn into_children(self) -> Vec<crate::WidgetModel> {
        vec![self.into_component()]
    }
}

impl<T: IntoComponent> IntoChildren for Vec<T> {
    fn into_children(self) -> Vec<crate::WidgetModel> {
        self.into_iter()
            .map(IntoComponent::into_component)
            .collect()
    }
}

impl<T: IntoComponent> IntoChildren for Option<T> {
    fn into_children(self) -> Vec<crate::WidgetModel> {
        self.into_iter()
            .map(IntoComponent::into_component)
            .collect()
    }
}

impl<T: IntoComponent, const N: usize> IntoChildren for [T; N] {
    fn into_children(self) -> Vec<crate::WidgetModel> {
        self.into_iter()
            .map(IntoComponent::into_component)
            .collect()
    }
}

pub trait Parent: Component + Sized {
    /// Where this declaration collects its children until the first layout.
    #[doc(hidden)]
    fn place_content(&mut self, slot: Option<&str>, children: impl IntoChildren) {
        self.base_mut().fill_content(slot, children);
    }

    /// **Append a child, or several** — a widget, an opaque subtree, or a `Vec`/array of
    /// them; see [`IntoChildren`].
    ///
    /// ```ignore
    /// Flex::column().child(header).child(body)
    /// Flex::column().child([header, body])
    /// DockFrame::new(name).child(ws.columns.iter().map(build).collect::<Vec<_>>())
    /// Flex::column().child(rooms.map(RoomRow::new))   // children that follow a value
    /// ```
    ///
    /// A widget that holds its callers' children in one of its own parts names that part with
    /// [`Base::content_area`](crate::component::Base::content_area) (HTML `<slot>`), and they land
    /// there; no widget writes a `child` of its own.
    fn child(mut self, c: impl IntoChildren) -> Self {
        self.place_content(None, c);
        self
    }

    /// **Put children in the slot named `slot`** — HTML `slot="actions"`: the part the widget names
    /// for it with [`Base::named_content_area`](crate::component::Base::named_content_area). A
    /// widget's own builder for a slot (a dialog's `action`) is this same door. A slot the widget
    /// declared as holding one thing ([`Base::single_content_area`](crate::component::Base::single_content_area)) is replaced, not added to.
    ///
    /// ```ignore
    /// Dialog::new("Close pane?").child(message).child_in_slot(Dialog::ACTIONS, cancel)
    /// ```
    fn child_in_slot(mut self, slot: &str, c: impl IntoChildren) -> Self {
        self.place_content(Some(slot), c);
        self
    }
}

/// **What [`MenuExt::context_menu`](super::MenuExt::context_menu) accepts: a menu, or a
/// way to make one.**
///
/// One method, two spellings, because both are honest ways to say the same thing:
///
/// ```
/// use heca_grid_ui::prelude::*;
/// use heca_grid_ui::widgets::{ContextMenu, Menu, MenuItem};
///
/// # fn build_menu(_: u64) -> ContextMenu { ContextMenu::new("m") }
/// let ctx = ContextMenu::new("pane").child(Menu::new("Pane", "…"));
/// Row::new().context_menu(ctx.clone());               // a value
/// Row::new().context_menu(move |_at| build_menu(7));  // a closure
/// ```
///
/// A [`ContextMenu`](crate::widgets::ContextMenu) is `Clone` — its content is plain data and `Rc`
/// closures — so the value form is a clone per opening, not a shared panel. Reach for the closure
/// when the menu's rows depend on state this widget's tree is not rebuilt on, or when building it
/// eagerly would be wasted work.
pub trait IntoContextMenu {
    /// Produce the menu to show, for a right-click at `at`. Called **each time** the menu is
    /// triggered.
    ///
    /// **The point is passed because a menu is always opened at one**, and some entries are answers
    /// about what is under it rather than about the widget as a whole — a terminal's *Open link*
    /// is the case that forced it: whether that entry exists depends on the exact cell clicked, so
    /// a builder that cannot see the point cannot decide. Without it the host had to work the menu
    /// out on the widget's behalf, which is how a pane's menu ended up hand-written in the mouse
    /// handler. Ignore it with `|_at|` when the menu does not vary.
    fn build(&self, at: heca_core::layout::Point) -> crate::widgets::ContextMenu;
}

impl IntoContextMenu for crate::widgets::ContextMenu {
    fn build(&self, _at: heca_core::layout::Point) -> crate::widgets::ContextMenu {
        self.clone()
    }
}

impl<F: Fn(heca_core::layout::Point) -> crate::widgets::ContextMenu> IntoContextMenu for F {
    fn build(&self, at: heca_core::layout::Point) -> crate::widgets::ContextMenu {
        self(at)
    }
}

#[cfg(test)]
mod tests {
    use super::Parent;
    use crate::{Component, Flex, Label};

    #[test]
    fn optional_children_use_the_same_container_path_without_empty_placeholders() {
        let absent = Flex::column().child(None::<Label>);
        assert!(absent.base().children.is_empty());
        let present = Flex::column().child(Some(Label::new("Optional")));
        assert_eq!(present.base().children.len(), 1);
        assert_eq!(
            present.base().children[0].text_summary().as_deref(),
            Some("Optional")
        );
    }
}
