//! [`ActiveMarker`] — how a [`Row`](super::Row)'s current state is shown.

/// How a row's current state is indicated. Set per context; the row carries the `current` bool,
/// the marker decides how it's shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum ActiveMarker {
    /// No marker — only the tinted bg + accent label (default; plain rows /
    /// dropdown options without a bar).
    #[default]
    None,
    /// Vivid left bar — the sidebar/nav current item.
    Bar,
    /// A pip in the left gutter — a selected menu/dropdown option (works for
    /// multi-select, where several rows are active at once).
    Check,
}
