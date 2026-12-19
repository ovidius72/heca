use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct TabsDemo {}

impl heca_grid_ui::component::View for TabsDemo {
    fn render(&self) -> impl Component {
        let report = |value: String| println!("[showcase] tabs -> {value}");
        Tabs::new()
            .child(
                Choice::new("files")
                    .child(Icon::new(Glyph::FolderOpen))
                    .child(Label::new("FILES")),
            )
            .child(
                Choice::new("issues")
                    .child(Label::new("ISSUES"))
                    .child(Badge::danger("3")),
            )
            .child(Choice::labeled("log", "LOG"))
            .default_value("issues")
            .on_change(report)
    }
}
