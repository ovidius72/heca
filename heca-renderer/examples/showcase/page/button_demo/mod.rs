use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ButtonDemo {
    theme: Rc<Theme>,
    ctl: ThemeCtl,
}

impl heca_grid_ui::component::View for ButtonDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        let ctl = self.ctl;
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            .child(Button::primary("DEFAULT").on_click(report_click("DEFAULT")))
            .child(Button::secondary("SECONDARY"))
            .child(Button::outline("OUTLINE"))
            .child(Button::ghost("GHOST"))
            .child(Button::link("LINK"))
            .child(Button::destructive("DESTRUCTIVE").on_click(report_click("DESTRUCTIVE")))
            // Theme switcher: click to cycle grid_tron → mocha → latte → …
            // The label shows the current theme name; the showcase tree is
            // rebuilt on change so every widget picks up the new palette.
            .child(
                Button::primary(format!("⇄ THEME: {}", theme.colors.name)).on_click(move |_| {
                    let next = (ctl.theme_idx.get_untracked() + 1) % THEME_NAMES.len();
                    ctl.theme_idx.set(next);
                }),
            )
    }
}
