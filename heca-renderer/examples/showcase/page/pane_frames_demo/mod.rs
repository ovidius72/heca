use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PaneFramesDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for PaneFramesDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        let colour_panel = Pane::new().bracketed();
        let coloured = colour_panel.base().scoped(|| signal(true));
        let accent = theme.colors.danger;

        // Five frames sharing the row equally; each is as tall as its label and its padding.
        Grid::new()
            .template_column("1fr 1fr 1fr 1fr 1fr")
            .gap(Spacing::S2)
            .child(
                Pane::new()
                    .frameless()
                    .padding(Spacing::S4)
                    .background(theme.colors.surface)
                    .child(
                        Label::new("None")
                            .size(WidgetSize::Small)
                            .color(theme.colors.muted),
                    ),
            )
            .child(
                Pane::new()
                    .bordered()
                    .padding(Spacing::S4)
                    .background(theme.colors.surface)
                    .border(theme.colors.border, theme.border_width())
                    .child(
                        Label::new("Bordered")
                            .size(WidgetSize::Small)
                            .color(theme.colors.accent),
                    ),
            )
            .child(
                // Bracketed: the self-contained corner reticle (driven by
                // `theme.border_width()`); no `.border()` — that would compete.
                Pane::new()
                    .bracketed()
                    .padding(Spacing::S4)
                    .background(theme.colors.surface)
                    .child(
                        Label::new("Bracketed")
                            .size(WidgetSize::Small)
                            .color(theme.colors.accent),
                    ),
            )
            .child(
                // Bordered with a per-pane width override: independent of the
                // global BORDER control (`theme.border_width()`). Used by the
                // self-themed sidebar shell (`[appearance] sidebar_border_width`). The
                // override is itself a theme value: the focus ring's width, a control's radius.
                Pane::new()
                    .bordered()
                    .border_width(theme.focus_border_width())
                    .radius(theme.control_radius())
                    .padding(Spacing::S4)
                    .background(theme.colors.surface)
                    .border(theme.colors.accent, 0.0)
                    .child(
                        Label::new("Own border")
                            .size(WidgetSize::Small)
                            .color(theme.colors.accent),
                    ),
            )
            .child(
                // Bracketed in its own colour: `.border_color(c)` colours the frame in
                // every style (the sidebar's `[appearance.sidebar] border_color`).
                colour_panel
                    .border_color(move || coloured.get().then_some(accent))
                    .padding(Spacing::S4)
                    .background(theme.colors.surface)
                    .child(Checkbox::new().value(coloured).label("Own colour")),
            )
    }
}
