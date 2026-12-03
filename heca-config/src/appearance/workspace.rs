//! **The workspace's spacing** — `[appearance.workspace]`: the scrolling area that holds the
//! columns, between the bars and the sidebars.

use super::*;
use heca_theme::Padding;

/// **`[appearance.workspace]`** — CSS `gap` and `padding` for the area the columns are laid out in.
///
/// `gap` is the space between two columns and between two panes stacked in a column, never at an
/// edge; `padding` is the space between the area's edge and the columns, every side, and
/// `padding_left` … each decide their own side (a longhand wins over the shorthand). Unset padding
/// is none: the columns touch the edges. niri says the same with `gaps` plus `struts` of `-gaps`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceAppearance {
    /// The space between columns and between stacked panes (logical px), CSS `gap`. `None` → 8.
    #[serde(default)]
    pub gap: Option<f32>,
    /// The space at every edge of the area (logical px), CSS `padding`. `None` → 0.
    #[serde(default)]
    pub padding: Option<f64>,
    /// CSS `padding-left`: the left edge alone, over [`Self::padding`].
    #[serde(default)]
    pub padding_left: Option<f64>,
    /// CSS `padding-right`.
    #[serde(default)]
    pub padding_right: Option<f64>,
    /// CSS `padding-top`.
    #[serde(default)]
    pub padding_top: Option<f64>,
    /// CSS `padding-bottom`.
    #[serde(default)]
    pub padding_bottom: Option<f64>,
}

impl WorkspaceAppearance {
    /// The area's padding per side: [`Self::padding`] (unset: none), then each longhand written.
    pub fn effective_padding(&self) -> Padding {
        Padding::css(
            self.padding.unwrap_or(0.0),
            [
                self.padding_left,
                self.padding_right,
                self.padding_top,
                self.padding_bottom,
            ],
        )
    }
}
