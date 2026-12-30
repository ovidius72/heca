//! [`MountedContribution`] — one dock seated in a region: its own name, its provider, and what
//! whoever placed it said about its size and place.

use crate::chrome::docks::contribution::ContainerId;
use crate::chrome::docks::regions::DockPlacement;
use crate::providers::{Provider, ProviderHandles};
use heca_grid_ui::component::RetainedOwner;

/// A provider seated in a region, independently of the current rendering of its body.
pub struct MountedContribution {
    /// **This seating's own name**, given by the host when it seated it.
    ///
    /// Usually the provider's id. When that id is already seated somewhere, the host numbers this
    /// one — so putting the same dock in both sidebars is two working placements, each with its own
    /// cursor, scroll position and letter, and **the caller names nothing**. It used to be written
    /// by hand at the call site (`::named("workspaces.right")`), which meant a plugin author placing
    /// a dock twice had to invent an id and know why.
    pub(super) id: ContainerId,
    pub(super) provider: RetainedOwner<Box<dyn Provider>>,
    /// What whoever added this dock said about its size and place — wins over the dock's own body.
    pub(super) placement: DockPlacement,
    pub(super) body_order: std::cell::Cell<Option<heca_grid_ui::order::Order>>,
    /// **The share the user gave it by hand** (the edge between two docks, a key, a script) — kept
    /// apart from `placement` on purpose: it is not part of the region's
    /// [`arrangement`](super::ChromeHost::arrangement), so resizing does not rebuild the region and
    /// the drag under the pointer survives. Applied over the placed share whenever it is built.
    pub(super) hand_share: Option<f32>,
    /// None until the window registers this placement's declarations.
    pub(super) handles: Option<ProviderHandles>,
}

impl MountedContribution {
    /// **This seating's own name** — see [`id`](Self::id).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// What whoever added this dock said about its size and place (`.flex` / `.order` on the dock
    /// when it was appended). Wins over what the dock's own body says.
    pub fn placement(&self) -> DockPlacement {
        self.placement
    }

    pub(crate) fn set_body_order(&self, order: Option<heca_grid_ui::order::Order>) {
        self.body_order.set(order);
    }

    pub(crate) fn shown_order(&self) -> heca_grid_ui::order::Order {
        self.placement
            .order
            .or(self.body_order.get())
            .unwrap_or_default()
    }

    /// The share the user gave this dock by hand, if any — it wins over the placed one.
    pub fn hand_share(&self) -> Option<f32> {
        self.hand_share
    }

    /// Does this container do anything with keyboard focus beyond scrolling?
    pub fn keyboard_navigable(&self) -> bool {
        self.provider.keyboard_navigable()
    }

    /// The underlying provider (for the render path to build its contribution).
    pub fn provider(&self) -> &dyn Provider {
        self.provider.as_ref()
    }

    /// Place the provider's current content without replacing its controller.
    pub(crate) fn present(&self, body: heca_grid_ui::WidgetModel) -> heca_grid_ui::WidgetModel {
        self.provider.present(body)
    }

    pub(super) fn owns(&self, action: &str) -> bool {
        self.handles
            .as_ref()
            .is_some_and(|handles| handles.actions.iter().any(|h| h.name() == action))
    }
}
