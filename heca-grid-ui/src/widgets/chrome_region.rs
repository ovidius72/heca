//! [`ChromeRegion`] — the generic **chrome region shell** that hosts Docks.
//!
//! One widget covers all four chrome regions: the left/right **sidebars**
//! (vertical) and the top/bottom **bars** (horizontal). It is a *dumb shell* —
//! an oriented, collapsible, mode-aware container that stacks
//! [`DockFrame`](super::DockFrame)s. It owns **no** workspace/tree/drag
//! semantics; those belong to the app-side Docks it hosts.
//!
//! **Mode-aware.** The region follows a [`RegionMode`] the host keeps and hands it with
//! [`mode`](ChromeRegion::mode): it sizes itself to the rail when collapsed and folds out of
//! layout when hidden. The app's named toggle action writes the host's signal, so mouse, keyboard
//! and RPC all reach the same path.
//!
//! Buildable now: orientation + mode + collapse sizing + hosting Docks. The
//! **icon-rail** rendering is built on the Dock side: a [`DockFrame`](super::DockFrame)
//! given the same mode signal via
//! [`DockFrame::rail`](super::DockFrame::rail) draws icon-only while the region is
//! [`RegionMode::CollapsedRail`]. Left as documented seams: **scrolling** an
//! overflowing region needs the renderer's `PushClip`/`PopClip` (shipped with
//! `ScrollRegion`); **dock-level drop targets** wire onto the shipped `drag/` framework.

use crate::builders::{LayoutExt as _, Parent, PresenceExt as _, StyleExt};
use crate::component::{Base, Component};
use crate::style::{Direction, Length};
use crate::widgets::Orientation as Axis;
use heca_reactive::{Signal, SignalGet, signal};

/// Display mode of a [`ChromeRegion`]. The host keeps it in a signal it hands to the region
/// ([`mode`](ChromeRegion::mode)) and to the region's rail-aware docks
/// ([`DockFrame::rail`](super::DockFrame::rail)); its toggle action writes that signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum RegionMode {
    /// Full extent — Docks shown normally.
    #[default]
    Expanded,
    /// Thin icon rail — Docks collapse to icon-only via
    /// [`DockFrame::rail`](super::DockFrame::rail).
    CollapsedRail,
    /// Removed from layout entirely (`display: none`).
    Hidden,
}

/// The oriented, collapsible shell that hosts Docks across all four regions.
///
/// ```ignore
/// let mode = signal(RegionMode::Expanded);                 // the host's; its toggle writes it
/// ChromeRegion::vertical()
///     .mode(mode)
///     .dock(DockFrame::new("FILES").rail(mode, Glyph::FolderOpen))
/// ```
pub struct ChromeRegion {
    base: Base,
    /// How it shows — what its hiding and its extent follow.
    mode: Signal<RegionMode>,
    /// Its extent along the collapsing axis while expanded.
    expanded: Signal<Length>,
    /// Its extent along the collapsing axis as a rail (and while hidden).
    rail: Signal<Length>,
}

#[heca_grid_ui_macros::props]
impl ChromeRegion {
    /// The region, declared once: hidden while its mode says so, and its collapsing (cross) axis
    /// sized to the expanded extent or to the rail, followed whenever the mode or an extent
    /// changes. The long axis stretches to fill the region's slot in the chrome.
    fn with(orientation: Axis) -> Self {
        let mode = signal(RegionMode::Expanded);
        let expanded = signal(Length::theme(crate::measure!(
            widgets.chrome_region.default_expanded
        )));
        let rail = signal(Length::theme(crate::measure!(
            widgets.chrome_region.default_rail
        )));
        let region = Self {
            base: Base::container(),
            mode,
            expanded,
            rail,
        }
        .hidden(move || mode.get() == RegionMode::Hidden);
        match orientation {
            // A vertical sidebar stacks its docks in a column and collapses its width; a
            // horizontal bar stacks them in a row and collapses its height.
            Axis::Vertical => region
                .direction(Direction::Column)
                .width(move || Self::extent(mode, expanded, rail)),
            Axis::Horizontal => region
                .direction(Direction::Row)
                .height(move || Self::extent(mode, expanded, rail)),
        }
    }

    /// The extent along the collapsing axis the mode asks for. The rail extent also stands in
    /// while hidden (size is then moot).
    fn extent(mode: Signal<RegionMode>, expanded: Signal<Length>, rail: Signal<Length>) -> Length {
        match mode.get() {
            RegionMode::Expanded => expanded.get(),
            RegionMode::CollapsedRail | RegionMode::Hidden => rail.get(),
        }
    }

    /// A vertical region — a left/right **sidebar**. Stacks Docks top-to-bottom;
    /// collapse shrinks its **width**.
    pub fn vertical() -> Self {
        Self::with(Axis::Vertical)
    }

    /// A horizontal region — a top/bottom **bar**. Stacks Docks left-to-right;
    /// collapse shrinks its **height**.
    pub fn horizontal() -> Self {
        Self::with(Axis::Horizontal)
    }

    /// **How the region shows** — a [`RegionMode`], or the host's signal of one, followed in
    /// place: the host hands the same signal to the region's rail-aware docks
    /// ([`DockFrame::rail`](super::DockFrame::rail)), and its toggle action writes it.
    #[heca_grid_ui_macros::prop]
    pub fn mode(mut self, mode: impl crate::builders::IntoLive<RegionMode>) -> Self {
        mode.into_live().layout_in(self.mode, &mut self.base);
        self
    }

    /// Expanded extent along the collapsing axis (sidebar width / bar height, px). Unset, the
    /// theme's `widgets.chrome_region.default_expanded`.
    #[heca_grid_ui_macros::prop]
    pub fn expanded_size(mut self, px: f32) -> Self {
        crate::builders::IntoLive::into_live(Length::Px(px))
            .layout_in(self.expanded, &mut self.base);
        self
    }

    /// Collapsed icon-rail extent along the collapsing axis (px). Unset, the theme's
    /// `widgets.chrome_region.default_rail`.
    #[heca_grid_ui_macros::prop]
    pub fn rail_size(mut self, px: f32) -> Self {
        crate::builders::IntoLive::into_live(Length::Px(px)).layout_in(self.rail, &mut self.base);
        self
    }

    /// Host a Dock (typically a [`DockFrame`](super::DockFrame)).
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn dock(self, c: impl crate::builders::IntoComponent) -> Self {
        self.child(c)
    }
}

impl Component for ChromeRegion {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl StyleExt for ChromeRegion {}
impl Parent for ChromeRegion {}
