use super::*;
mod change_row;
use change_row::{Change, ChangeRow};
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct SourceControl {
    mode: Signal<RegionMode>,
    nav: Signal<Option<NavExample>>,
}

impl heca_grid_ui::component::View for SourceControl {
    fn render(&self) -> impl Component {
        let nav = self.nav;
        DockFrame::new("SOURCE CONTROL")
            .rail(self.mode, Glyph::GitBranch)
            .nav_selected(move || nav.get() == Some(NavExample::Dock))
            .on_click(move |_| nav.set(Some(NavExample::Dock)))
            .header_actions(Badge::warning("3"))
            .child(ChangeRow::new("chrome_region.rs", Change::Modified))
            .child(ChangeRow::new("showcase.rs", Change::Added))
            .child(ChangeRow::new("old_sidebar.rs", Change::Deleted))
    }
}
