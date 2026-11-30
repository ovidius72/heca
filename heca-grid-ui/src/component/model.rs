//! An owned component tree with private allocation and ordinary builder placement.

use super::Component;
use std::ops::{Deref, DerefMut};

/// An owned widget tree whose concrete type is chosen at runtime.
///
/// Native authors return ordinary components; factories and child builders create this value
/// internally. A model can be placed through the same `.child(...)` builder as any widget.
/// Its allocation is private:
///
/// ```compile_fail
/// use heca_grid_ui::{Label, WidgetModel};
/// let model = WidgetModel { inner: Box::new(Label::new("private")) };
/// ```
pub struct WidgetModel {
    inner: Box<dyn Component>,
}

impl WidgetModel {
    /// Own a concrete component. Ordinary child/factory builders do this conversion for callers.
    pub fn new(component: impl Component + 'static) -> Self {
        Self {
            inner: Box::new(component),
        }
    }
}

/// **A widget already built still takes its place** — `.flex(..)` and `.order(..)`, spelled as on
/// any widget (see [`LayoutExt`](crate::builders::LayoutExt)).
///
/// Whoever decides where a built widget sits is not always whoever built it: a bar's item is built
/// by its author, and the user's config, an RPC call or the code that added it says how many parts
/// it takes and where it goes. They write the same line the author would have, on the model:
///
/// ```ignore
/// let item = item.build(cx).flex(2.0).order(-1);
/// ```
///
/// Both go through the widget's [`authored_style_mut`](Component::authored_style_mut), the style
/// every builder addresses, so a widget that keeps its visible panel apart from its runtime root
/// (a `Dialog`) is placed by the panel, exactly as `.flex(..)` on it would.
impl WidgetModel {
    /// CSS `flex: <parts>` — see [`LayoutExt::flex`](crate::builders::LayoutExt::flex).
    pub fn flex(mut self, parts: f32) -> Self {
        self.inner.set_flex(parts);
        self
    }

    /// CSS `order` — see [`LayoutExt::order`](crate::builders::LayoutExt::order).
    pub fn order(mut self, order: impl Into<crate::order::Order>) -> Self {
        self.inner
            .authored_style_mut()
            .layout
            .set_order(order.into());
        self
    }
}

impl<C: Component + 'static> From<C> for WidgetModel {
    fn from(component: C) -> Self {
        Self::new(component)
    }
}

impl Deref for WidgetModel {
    type Target = dyn Component;
    fn deref(&self) -> &Self::Target {
        self.inner.as_ref()
    }
}

impl DerefMut for WidgetModel {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner.as_mut()
    }
}

impl AsRef<dyn Component> for WidgetModel {
    fn as_ref(&self) -> &(dyn Component + 'static) {
        self.inner.as_ref()
    }
}

impl AsMut<dyn Component> for WidgetModel {
    fn as_mut(&mut self) -> &mut (dyn Component + 'static) {
        self.inner.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::Order;
    use crate::widgets::{Dialog, Flex};

    /// A built widget is placed with the same words as an unbuilt one, and lands in the same slot.
    #[test]
    fn a_built_widget_takes_flex_and_order_like_an_unbuilt_one() {
        let built = WidgetModel::new(Flex::row()).flex(2.0).order(-1);
        let direct = crate::builders::LayoutExt::order(
            crate::builders::LayoutExt::flex(Flex::row(), 2.0),
            -1,
        );
        assert_eq!(built.authored_style().layout.flex, Some(2.0));
        assert_eq!(built.authored_style().layout.order, Some(Order::from(-1)));
        assert_eq!(
            built.authored_style().layout.flex,
            direct.authored_style().layout.flex
        );
        assert_eq!(
            built.authored_style().layout.order,
            direct.authored_style().layout.order
        );
    }

    /// A widget that keeps its visible panel apart from its runtime root is placed by the panel,
    /// the style every builder addresses — not by the root, which would be ignored.
    #[test]
    fn a_widget_with_its_own_panel_style_is_placed_by_the_panel() {
        let placed = WidgetModel::new(Dialog::new("t")).flex(3.0);
        assert_eq!(placed.authored_style().layout.flex, Some(3.0));
        assert_eq!(placed.base().style.layout.flex, None);
    }
}
