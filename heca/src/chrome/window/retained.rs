//! **The kept chrome tree** — what it holds beside the widgets, and when it is rebuilt.

use crate::chrome::DragItemRegistry;

/// A **retained** chrome tree + the signature of the state that produced it. The
/// tree is rebuilt only when [`ChromeShape::signature`] changes; otherwise it is just
/// re-laid-out and painted each frame. This keeps the widget signals alive across
/// frames (no per-frame signal churn) and gives a live tree to dispatch events into
/// (F4.2). The collapsed sidebar rail is still hand-drawn in `render.rs`.
pub(crate) struct RetainedChrome {
    pub(crate) sig: u64,
    /// Maps each draggable/droppable row's **own name** back to *what it is* (pane / column /
    /// workspace) — the component's own knowledge, kept beside the tree that wrote it. Populated
    /// during [`build_chrome_root`](crate::chrome::build_chrome_root) and read back when a drag
    /// starts and when the framework hands back a drop. A name is never parsed here.
    pub(crate) drag_items: DragItemRegistry,
    /// **The [`InteractionSource`](crate::app::interaction::InteractionSource) every intent from
    /// this tree is dispatched with** — taken from the emitter that built it, never restated.
    ///
    /// It is here so that *asking whether a gesture would be allowed* and *running it* ask the
    /// identical question. The `prefix+/` picker judged its candidates as `Keyboard` while this
    /// tree dispatches as `MouseLeftSidebar`; the two resolved to different domains, so the picker
    /// offered letters in `Container` that execution then refused in `Floating` — a letter that did
    /// nothing. Guessing the source in the filter was the bug; there is one authority and this is a
    /// copy of it, made at construction.
    pub(crate) intent_source: crate::app::interaction::InteractionSource,
}

/// **What the chrome tree is built from, read out of the app** — so the rebuild rule
/// ([`signature`](Self::signature)) is a function of these alone, and a test can hold it.
pub(crate) struct ChromeShape<'a> {
    /// The window's display scale: a new scale rebuilds.
    pub(crate) scale_factor: f64,
    /// The lines each sidebar card view shows.
    pub(crate) views: crate::chrome::panes::pane_items::PaneViews,
    pub(crate) active_workspace: usize,
    pub(crate) host: &'a crate::chrome::ChromeHost,
    pub(crate) bars: &'a crate::chrome::BarHost,
    pub(crate) chrome: &'a crate::chrome::SharedChromeState,
    /// This window's title.
    pub(crate) title: &'a str,
    /// The window this one follows, and that window's title.
    pub(crate) following: Option<(u64, Option<&'a str>)>,
}

impl ChromeShape<'_> {
    /// Hash of what the chrome tree shows that changes while the app runs: the scale and the
    /// sidebar content. When it changes the retained tree is rebuilt; otherwise the tree is reused
    /// (re-laid-out and painted only).
    ///
    /// **The font zoom is not here.** The window is laid out with a theme carrying the zoomed UI
    /// font, and every text, space and size step is resolved against it at layout — so a zoom
    /// re-lays the kept tree out and rebuilds nothing.
    ///
    /// **The window's size and the sidebars' widths are not here**: the frame is laid out at the
    /// window's size on every pass, and each sidebar follows its own width, so a resize or a new
    /// width re-lays the kept tree out and rebuilds nothing.
    ///
    /// **Style is not here.** The theme and the appearance settings change only on a config reload,
    /// and a reload drops the whole tree, so a new setting needs nothing added here.
    pub(crate) fn signature(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hsh = std::collections::hash_map::DefaultHasher::new();
        self.scale_factor.to_bits().hash(&mut hsh);
        // The view a card shows is followed by the card itself; which lines exist in each view is
        // not, so a reload that changes the lists rebuilds the rows.
        for name in self.views.names() {
            name.hash(&mut hsh);
        }
        // The active workspace (which gets the accent wash + count badge) is structural
        // enough to rebuild on a workspace SWITCH — but pane-to-pane focus *within* a
        // workspace must NOT rebuild: pane/column `active` + the status text are bound
        // signals (`sync_chrome_signals`), deliberately excluded from this signature.
        //
        // **A pane's runtime is not in here.** Every metadata line on a sidebar card is attached
        // always and shows or hides itself, so a runtime change needs no rebuild.
        self.active_workspace.hash(&mut hsh);
        // Which docks each region holds, in what order and how big: a move from any path rebuilds.
        self.host.arrangement(&mut hsh);
        // Which items each bar holds, in what part and order: a move from any path rebuilds.
        self.bars.arrangement(&mut hsh);
        // A dock folded to its header takes a different share, so a fold rebuilds the region.
        for region in crate::chrome::RegionId::ALL {
            for mounted in self.host.contributions(region) {
                self.chrome
                    .is_container_collapsed(mounted.id())
                    .hash(&mut hsh);
            }
        }
        for ws in &self.chrome.workspaces.tree().workspaces {
            ws.ws_idx.hash(&mut hsh);
            ws.name.hash(&mut hsh);
            ws.collapsed.hash(&mut hsh);
            for c in &ws.columns {
                c.col_idx.hash(&mut hsh);
                c.collapsed.hash(&mut hsh);
                for p in &c.panes {
                    p.pane_id.0.hash(&mut hsh);
                    p.name.hash(&mut hsh);
                }
                u8::MAX.hash(&mut hsh); // column separator in the hash stream
            }
            for p in &ws.floating_panes {
                p.pane_id.0.hash(&mut hsh);
                p.name.hash(&mut hsh);
            }
            u64::MAX.hash(&mut hsh); // workspace separator
        }
        // The top bar shows this window's title and, while following, the window it follows — so
        // a change to either (including the followed window's own rename) must rebuild the tree.
        self.title.hash(&mut hsh);
        self.following.hash(&mut hsh);
        hsh.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::ChromeShape;

    /// **The rule reads only what the tree is built from** — the same inputs give the same hash,
    /// and a new display scale, which the tree is rebuilt for, changes it. A font zoom is not an
    /// input at all: the kept tree is laid out again at the zoomed font.
    #[test]
    fn the_same_shape_keeps_its_signature_a_scale_changes_it() {
        let chrome = crate::chrome::SharedChromeState::new(
            heca_grid_ui::Length::Px(280.0),
            heca_grid_ui::Length::Px(260.0),
        );
        let host = crate::chrome::ChromeHost::new(chrome.events());
        let bars = crate::chrome::BarHost::new();
        let lines = crate::chrome::PaneRowLines::default();
        let sidebar = heca_config::appearance::SidebarAppearance::default();
        let shape = |scale_factor: f64| ChromeShape {
            scale_factor,
            views: lines.views(&sidebar),
            active_workspace: 0,
            host: &host,
            bars: &bars,
            chrome: &chrome,
            title: "heca",
            following: None,
        };
        let at_rest = shape(2.0).signature();
        assert_eq!(
            shape(2.0).signature(),
            at_rest,
            "the same inputs: the same tree"
        );
        assert_ne!(shape(1.0).signature(), at_rest, "another scale rebuilds");
    }
}
