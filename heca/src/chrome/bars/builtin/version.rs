//! **heca's own version** — the number it was built as, at the bottom bar's right edge.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::IdentityExt;
use heca_grid_ui::widgets::Label;

pub(super) struct Version {
    id: String,
}

impl Version {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl BarItem for Version {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
        Label::new(env!("CARGO_PKG_VERSION")).key(&self.id).into()
    }
}
