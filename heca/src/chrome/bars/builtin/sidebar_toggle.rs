//! **The sidebar's collapse button** — a small arrow in the top bar that shows or hides one sidebar.
//!
//! It stays on screen when its sidebar is hidden, so the same button brings it back, and its arrow
//! flips with the sidebar's one visible/hidden state: shown → it points at the edge (hide); hidden →
//! it points away (show).

use super::super::item::BarItem;
use crate::chrome::{ActionShortcuts, RegionId, WidgetModel, action_tooltip};
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::{EventExt, IdentityExt, LayoutExt, ToneExt};
use heca_grid_ui::widgets::{Glyph, Icon, IconButton};
use heca_grid_ui::{Tone, WidgetSize};

/// One sidebar's toggle: the action it runs, the sidebar it shows, and the arrow for each state.
pub(super) struct SidebarToggle {
    action: &'static str,
    region: RegionId,
    shown: Glyph,
    hidden: Glyph,
}

impl SidebarToggle {
    /// The left sidebar's toggle, at the top bar's left edge.
    pub(super) fn left() -> Self {
        Self {
            action: "sidebar_left",
            region: RegionId::LeftSidebar,
            shown: Glyph::ArrowLineLeft,
            hidden: Glyph::ArrowLineRight,
        }
    }

    /// The right sidebar's toggle, at the top bar's right edge.
    pub(super) fn right() -> Self {
        Self {
            action: "sidebar_right",
            region: RegionId::RightSidebar,
            shown: Glyph::ArrowLineRight,
            hidden: Glyph::ArrowLineLeft,
        }
    }
}

impl BarItem for SidebarToggle {
    /// Its identity is the action it runs, not the arrow it shows: both toggles flip their glyph
    /// with the sidebar, so a name derived from the glyph changes under the user every time they use
    /// the button, and the two can even derive the same one at once — which moved the `prefix+/`
    /// letters on every pick. The action name is stable through both states.
    fn id(&self) -> &str {
        self.action
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        let glyph = if cx.state().region_visible(self.region) {
            self.shown
        } else {
            self.hidden
        };
        let label = cx
            .action_catalog()
            .and_then(|catalog| catalog.label(self.action))
            .unwrap_or(self.action);
        let button = IconButton::new(Icon::new(glyph).content_tone(Tone::Muted))
            .key(self.action)
            .size(WidgetSize::Small)
            // One gesture, named: a click and a `prefix+/` pick both run the action, and the chrome
            // root's listener sends it as a gesture in the chrome — the button carries no emitter.
            .on_press(crate::chrome::Intent::new(self.action));
        match cx.action_shortcuts() {
            Some(shortcuts) => action_tooltip(button, self.action, label, shortcuts),
            None => action_tooltip(button, self.action, label, &ActionShortcuts::default()),
        }
        .into()
    }
}
