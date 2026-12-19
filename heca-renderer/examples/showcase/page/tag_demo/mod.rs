use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct TagDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for TagDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            // Segmented status-bar chip: path · branch · diff-stat (colored).
            .child(
                Tag::new("~/repos/do-things")
                    .leading(
                        Icon::new(Glyph::Folder)
                            .size(SizeStep::S3)
                            .color(theme.colors.muted),
                    )
                    .segment(
                        Flex::row()
                            .align("center")
                            .gap(Spacing::S2)
                            .child(
                                Icon::new(Glyph::GitBranch)
                                    .size(SizeStep::S3)
                                    .color(theme.colors.muted),
                            )
                            .child(
                                Label::new("main")
                                    .color(theme.colors.foreground)
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    )
                    .segment(
                        Flex::row()
                            .align("center")
                            .gap(Spacing::S2)
                            .child(
                                Icon::new(Glyph::File)
                                    .size(SizeStep::S3)
                                    .color(theme.colors.muted),
                            )
                            .child(
                                Label::new("5")
                                    .color(theme.colors.foreground)
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            )
                            .child(
                                Label::new("+152")
                                    .color(theme.colors.success)
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            )
                            .child(
                                Label::new("-12")
                                    .color(theme.colors.danger)
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    ),
            )
            .child(
                Tag::new("feature/grid-ui")
                    .leading(
                        Icon::new(Glyph::GitBranch)
                            .size(SizeStep::S3)
                            .color(theme.colors.accent),
                    )
                    .color(theme.colors.accent),
            )
            .child(Tag::new("rust").color(theme.colors.success))
    }
}
