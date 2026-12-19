use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ToggleDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for ToggleDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        let toggle_row = |toggle: Toggle, label: &str, color: Color| {
            Flex::row()
                .gap(Spacing::S4)
                .align("center")
                .child(toggle)
                .child(Label::new(label).color(color))
        };
        let report = |on: bool| println!("[showcase] toggle -> {on}");
        Flex::column()
            .gap(Spacing::S4)
            .child(toggle_row(
                Toggle::new().default_value(true).on_change(report),
                "GRID UPLINK",
                theme.colors.accent,
            ))
            .child(toggle_row(
                Toggle::new().default_value(true).on_change(report),
                "AUTO-SCAN",
                theme.colors.accent,
            ))
            // Disabled + off: stealth look, muted ("opaque") label.
            .child(toggle_row(
                Toggle::new().disabled(true),
                "STEALTH MODE",
                theme.colors.muted,
            ))
            // Disabled + on: active-but-locked, colored label.
            .child(toggle_row(
                Toggle::new().value(true).disabled(true),
                "LOCKED OUT",
                theme.colors.accent,
            ))
    }
}
