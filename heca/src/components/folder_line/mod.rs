//! [`FolderLine`] — a working directory, as a line of metadata under a name.

use heca_grid_ui::builders::{LayoutExt, LiveValue, Parent, PresenceExt};
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::style::{Length, Spacing};
use heca_grid_ui::widgets::{Ellipsis, Flex, Glyph, Icon, Label};

/// **Where something is** — a folder glyph and a path beside it, cut from the front so the end of
/// the path survives, with the whole path on hover.
///
/// heca's sidebar pane row and the exposé's pane card show a pane's directory with it, and an
/// extension shows a folder the same way by placing the same line — one shape, so two surfaces
/// cannot describe the same folder two different ways.
///
/// ```ignore
/// use heca::{FolderLine, FolderLineProps as _};
/// use heca_grid_ui::style::{Spacing, WidgetSize};
/// use heca_grid_ui::LayoutExt as _;
///
/// let path = signal("~/projects/heca".to_string());   // yours: follow a `cd` without a rebuild
/// let card = Flex::column()
///     .child(name)
///     .child(FolderLine::new(path).indent(Spacing::S2).size(WidgetSize::Caption));
/// path.set("~/projects/other".into());      // the line updates in place
/// path.set(String::new());                  // an empty path hides the line, and its gap
/// ```
///
/// **An empty path is no line at all**, not an empty row with a folder in it: the line takes no
/// space while it has nothing to say, and comes back when a path arrives — so place it always,
/// even before the directory is known. Its size is the size of where it is placed, or the one
/// given with `.size(..)` like any widget's — metadata under a name is usually
/// [`WidgetSize::Caption`](heca_grid_ui::style::WidgetSize::Caption). Its colour is the text colour
/// of where it is placed: "where is this" is a primary fact, not a muted one.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub struct FolderLine {
    /// The path, as the user should read it (heca shows a pane's directory home-relative) — fixed,
    /// or a value that changes, followed in place. Empty hides the line.
    path: LiveValue<String>,
    /// **How far the line sits in from the name above it.** Unset: not at all. It is the line's
    /// own padding, so it goes when the line hides.
    #[optional]
    indent: Option<Spacing>,
}

impl View for FolderLine {
    fn render(&self) -> impl Component {
        Flex::row()
            .align("center")
            .gap(Spacing::S1_5)
            .padding_x(self.indent.unwrap_or(Spacing::S0))
            // **Never wider than what holds it** — CSS `max-width: 100%` — so the path is cut at
            // its holder's edge. A row sized by its content is as wide as the whole path (text that
            // does not wrap counts all of it), so where the holder does not stretch it — a column
            // that centres it (the exposé's card), one with no width of its own — it grew past the
            // holder instead of being cut. See `docs/widgets.md` → Label → "Where it is cut".
            .max_width(Length::FULL)
            .child(Icon::new(Glyph::Folder))
            // **Cut from the FRONT, so the tail survives**: `…/projects/heca` says more than
            // `~/projects/he…`, and a path's last components are the ones that tell two apart.
            .child(Label::new(self.path.clone()).truncate(Ellipsis::Start))
            // No path, no line — and no gap spent on it by what holds it.
            .hidden(self.path.clone().map(|path| path.is_empty()))
    }
}

#[cfg(test)]
mod tests;
