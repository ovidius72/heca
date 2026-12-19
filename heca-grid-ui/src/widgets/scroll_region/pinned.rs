use super::{PinnedScroll, ScrollRegion, attention::Attention};
use crate::{WidgetModel, builders::IntoComponent};

/// A widget to place above scroll content, or a factory that takes its region's live facts
/// and reveal command. Both forms use [`ScrollRegion::pinned`].
pub trait IntoPinned<M> {
    #[doc(hidden)]
    fn in_region(self, region: &mut ScrollRegion) -> WidgetModel;
}

impl<T: IntoComponent> IntoPinned<()> for T {
    fn in_region(self, _: &mut ScrollRegion) -> WidgetModel {
        self.into_component()
    }
}

impl<F, T> IntoPinned<fn(PinnedScroll) -> T> for F
where
    F: FnOnce(PinnedScroll) -> T,
    T: IntoComponent,
{
    fn in_region(self, region: &mut ScrollRegion) -> WidgetModel {
        self(region.pinned_scroll()).into_component()
    }
}

impl ScrollRegion {
    pub(super) fn pinned_scroll(&mut self) -> PinnedScroll {
        let model = self.attention.unwrap_or_else(|| Attention::install(self));
        self.attention = Some(model);
        model.pin
    }
}
