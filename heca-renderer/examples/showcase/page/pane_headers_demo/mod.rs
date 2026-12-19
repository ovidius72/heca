use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PaneHeadersDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for PaneHeadersDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Flex::row()
            .gap(Spacing::S3)
            .align("start")
            // Idle terminal pane: location · shell name.
            .child(
                Pane::new()
                    .bordered()
                    .padding(Spacing::S2)
                    .gap(Spacing::S2)
                    .background(theme.colors.surface)
                    .border(theme.colors.border, theme.border_width())
                    .child(
                        Tag::new("~/projects/heca")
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
                                        Icon::new(Glyph::Terminal)
                                            .size(SizeStep::S3)
                                            .color(theme.colors.muted),
                                    )
                                    .child(
                                        Label::new("zsh")
                                            .italic(true)
                                            .color(theme.colors.drag_ghost_fg)
                                            .font_size(heca_grid_ui::style::TextSize::Xs),
                                    ),
                            ),
                    )
                    .child(
                        Label::new("idle")
                            .size(WidgetSize::Small)
                            .color(theme.colors.muted),
                    ),
            )
            // Running pane: full header = segments (left) + action buttons
            // (right). The app's pane info bar is exactly this — a segment `Tag`
            // and an `IconButton` cluster (default split + close, each a tooltip'd
            // action with its keybind) laid out space-between inside the pane top.
            .child(
                Pane::new()
                    .bordered()
                    .padding(Spacing::S2)
                    .gap(Spacing::S2)
                    .background(theme.colors.surface)
                    .border(theme.colors.border, theme.border_width())
                    .child(
                        Flex::row()
                            .width(Length::FULL)
                            .align("center")
                            .justify("space-between")
                            .child(
                                Tag::new("Neovim")
                                    .leading(
                                        Icon::new(Glyph::FileCode)
                                            .size(SizeStep::S3)
                                            .color(theme.colors.accent),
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
                                                Label::new("…phase-7")
                                                    .color(theme.colors.foreground)
                                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                                            ),
                                    )
                                    .color(theme.colors.accent),
                            )
                            .child(
                                Flex::row()
                                    .align("center")
                                    .gap(Spacing::Px)
                                    .child(
                                        Tooltip::new(
                                            IconButton::new(
                                                Icon::new(Glyph::SquareSplitVertical)
                                                    .color(theme.colors.foreground)
                                                    .size(SizeStep::S4),
                                            )
                                            .cell(heca_grid_ui::style::Size::S6),
                                            "Add pane  ⌃B V",
                                        )
                                        .side(TooltipSide::Bottom),
                                    )
                                    .child(
                                        Tooltip::new(
                                            IconButton::new(
                                                Icon::new(Glyph::XSquare)
                                                    .color(theme.colors.danger)
                                                    .size(SizeStep::S4),
                                            )
                                            .cell(heca_grid_ui::style::Size::S6)
                                            .accent(theme.colors.danger),
                                            "Close  ⌃B X",
                                        )
                                        .side(TooltipSide::Bottom),
                                    ),
                            ),
                    )
                    .child(
                        Label::new("running")
                            .size(WidgetSize::Small)
                            .color(theme.colors.muted),
                    ),
            )
    }
}
