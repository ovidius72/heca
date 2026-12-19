//! One column, reduced to the plain data its shell renders from.
//!
//! Nothing here knows about `AppState`, a window or a GPU: [`super`] gathers these from the session
//! and hands them down, which is what lets every component below be tested headless.

use heca_core::layout::{ColumnId, PaneId};

/// Everything the column shell needs, for one column.
///
/// The rect is **given**, never computed — `heca-core`'s scrolling engine places columns and this
/// only reflects the result. A component that computed its own geometry would be taking over the
/// layout engine's job.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ColumnShellModel {
    /// The column's own identity — stable across a split, which is what a key is built from.
    pub(crate) col_id: ColumnId,
    /// Absolute logical-pixel rect the scrolling engine placed this column at.
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    /// **Which pane a pick on this column goes to** — its active one.
    ///
    /// Picking a column means "take me there", and where a column *is* is the pane you would land
    /// on. It reuses `focus_pane` rather than adding a focus-column action: the column has no
    /// keyboard of its own, so a new verb would resolve to this one anyway.
    pub(crate) focus_pane: Option<PaneId>,
    /// **The panes in this column**, in the order the layout engine placed them, each carrying the
    /// absolute rect it was given.
    ///
    /// A column is where a pane lives, so the panes are its children — which is what lets one move
    /// between containers the way a div does. Their rects stay **given**: the WM owns pane
    /// geometry, and a column that stacked them would lose the space the WM left between them.
    pub(crate) panes: Vec<crate::chrome::panes::pane::PaneShellModel>,
}
