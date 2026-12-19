//! **The kept chrome tree** — what it holds beside the widgets, and when it is rebuilt.

use crate::chrome::{ChromeHost, ChromeIntentEmitter, DragItemRegistry};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ChromeSignature {
    content: u64,
    dock_arrangement: u64,
}

/// What accompanies the window's retained chrome tree. Content changes rebuild it;
/// a dock arrangement alone transfers existing seats between the retained sidebar stacks.
pub(crate) struct RetainedChrome {
    pub(crate) sig: ChromeSignature,
    /// Maps each draggable/droppable row's **own name** back to *what it is* (pane / column /
    /// workspace) — the component's own knowledge, kept beside the tree that wrote it. Populated
    /// during [`build_chrome_root`](crate::chrome::build_chrome_root) and read back when a drag
    /// starts and when the framework hands back a drop. A name is never parsed here.
    pub(crate) drag_items: DragItemRegistry,
    /// The emitter that built the tree: the picker reads its source, new drop places use it too.
    pub(crate) emit: ChromeIntentEmitter,
}

impl RetainedChrome {
    /// Keep a clean frame untouched, or move its existing dock seats. A changed content
    /// input needs a new build, even if a dock happened to move in the same frame.
    pub(crate) fn keep(
        &mut self,
        next: ChromeSignature,
        window: &mut heca_grid_ui::runtime::WindowTree<heca_grid_ui::Flex>,
        host: &ChromeHost,
    ) -> bool {
        if self.sig.content != next.content {
            return false;
        }
        if self.sig.dock_arrangement != next.dock_arrangement {
            super::scene::rearrange_docks(
                window.tree_mut(),
                host,
                &mut self.drag_items,
                Some(&self.emit),
            );
            self.sig = next;
        }
        true
    }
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
    pub(crate) fn signature(&self) -> ChromeSignature {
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
        self.host.body_revision().hash(&mut hsh);
        let mut docks = std::collections::hash_map::DefaultHasher::new();
        self.host.arrangement(&mut docks);
        // Which items each bar holds, in what part and order: a move from any path rebuilds.
        self.bars.arrangement(&mut hsh);
        // A dock folded to its header takes a different share, so a fold rebuilds the region.
        self.chrome.hash_folded(&mut hsh);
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
        ChromeSignature {
            content: hsh.finish(),
            dock_arrangement: docks.finish(),
        }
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
