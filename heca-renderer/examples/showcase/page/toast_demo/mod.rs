use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ToastDemo {}

impl heca_grid_ui::component::View for ToastDemo {
    fn render(&self) -> impl Component {
        Flex::column()
            .gap(Spacing::S3)
            .child(Toast::success("Build succeeded").body_text("12 crates compiled in 4.2s"))
            .child(
                Toast::danger("Connection lost")
                    .body_text("Reconnecting to the grid…")
                    // Two actions, each a real Button: the card places them and publishes its
                    // severity, so they tone themselves — and `prefix+/` letters them with
                    // nothing declared.
                    .action(Button::outline("Retry").on_click(report_click("toast-retry")))
                    .action(Button::ghost("Details").on_click(report_click("toast-details")))
                    .on_dismiss(|| println!("[showcase] toast-dismiss clicked")),
            )
            // A COMPOSED body: the slot takes any component, not just a line of text — so a
            // notification can carry structure. Neither Label names a colour; the body slot
            // is painted under the theme's muted token and the card publishes its severity.
            .child(
                Toast::warning("Build finished with warnings")
                    .body(
                        Flex::column()
                            .gap(Spacing::Px)
                            .child(Label::new("3 warnings in heca-grid-ui"))
                            .child(
                                Label::new("cargo check exited 0")
                                    .font_size(heca_grid_ui::style::TextSize::Xs),
                            ),
                    )
                    .action(Button::from("Open log").on_click(report_click("toast-log")))
                    .action(Button::ghost("Ignore").on_click(report_click("toast-ignore"))),
            )
            // A clickable card with no body — the inline "notification row" case.
            .child(Toast::info("New message from GRID-7").on_click(report_click("toast-open")))
    }
}
