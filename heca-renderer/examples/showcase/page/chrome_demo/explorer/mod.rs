use super::*;
mod file_row;
use file_row::{FileRow, FileRowProps};
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct Explorer {
    mode: Signal<RegionMode>,
}

impl heca_grid_ui::component::View for Explorer {
    fn render(&self) -> impl Component {
        let selected = signal("main.rs");
        DockFrame::new("EXPLORER")
            .rail(self.mode, Glyph::FolderOpen)
            .current(true)
            .header_actions(Badge::accent("3"))
            .child(
                ItemGroup::new("src")
                    .child(FileRow::new("main.rs", selected).tone(Tone::Accent))
                    .child(FileRow::new("chrome_region.rs", selected))
                    .child(FileRow::new("dock_frame.rs", selected)),
            )
            .child(
                ItemGroup::new("tests")
                    .default_open(false)
                    .child(FileRow::new("phase_a.rs", selected).tone(Tone::Muted)),
            )
    }
}
