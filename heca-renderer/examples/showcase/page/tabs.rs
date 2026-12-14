use super::*;

pub(super) fn build(_cx: &DemoCx<'_>) -> Tabs {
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
