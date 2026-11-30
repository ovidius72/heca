//! **heca's own bar items** — the words and controls the bars ship with, each added through the
//! same door a plugin uses.
//!
//! None of them is special to the shell: the bar asks each for a name and its content, and lays it
//! out. A user moves or hides any of them with `[[bar_items]]`, and a program built on heca can take
//! one out and put its own in its place.
//!
//! The look of each is the look the bars had before they were items — the title pill, the sidebar
//! toggles, the status line — so nothing visible changes just because the bars became pluggable.

mod column_dots;
mod sidebar_toggle;
mod status_line;
mod version;
mod window_title;
mod workspace_name;

use super::bars;
use super::item::BarId;

/// **Add heca's own items to the two bars** — called once at start, before the window builds its
/// chrome. An item reads everything it shows from the context it is built with, so nothing is
/// captured here and a reload shows the new keys and names.
pub(crate) fn register_defaults() {
    bars(BarId::Top.as_str())
        .start(sidebar_toggle::SidebarToggle::left)
        .start(|| window_title::WindowTitle::new("window_title"))
        .center(|| workspace_name::WorkspaceName::new("workspace_name"))
        .end(sidebar_toggle::SidebarToggle::right);
    bars(BarId::Bottom.as_str())
        .start(|| status_line::StatusLine::new("status"))
        .center(|| column_dots::ColumnDots::new("column_dots"))
        .end(|| version::Version::new("version"));
}
