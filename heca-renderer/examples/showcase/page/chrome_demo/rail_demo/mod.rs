use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct RailDemo {
    theme: Rc<Theme>,
    rail: DemoRail,
}

impl heca_grid_ui::component::View for RailDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        let selected_rail = self.rail.selected;
        let rail_hints = &self.rail.hints;
        let rail_icons = [
            (Glyph::Terminal, theme.colors.success),
            (Glyph::FileCode, theme.colors.accent),
            (Glyph::GitBranch, theme.colors.warning),
            (Glyph::Gear, theme.colors.foreground),
            (Glyph::Warning, theme.colors.danger),
        ];
        let workspaces_rail = Flex::column().gap(Spacing::S2).align("center").child(
            rail_icons
                .into_iter()
                .zip(rail_hints)
                .enumerate()
                .map(|(i, ((glyph, color), hint))| {
                    KeyHint::new()
                        .child(
                            RailCell::new(Icon::new(glyph).color(color))
                                .current(move || selected_rail.get() == i)
                                .on_click(move |_| selected_rail.set(i)),
                        )
                        .hint(*hint)
                        .hint_position(HintPosition::Center)
                })
                .collect::<Vec<_>>(),
        );
        Flex::column()
            .gap(Spacing::S2)
            .align("center")
            .child(
                Label::new("WS")
                    .color(theme.colors.muted)
                    .font_size(heca_grid_ui::style::TextSize::Xs),
            )
            .child(workspaces_rail)
    }
}
