//! **The showcase's dialog** — a modal question with a rich, scrolling body.
//!
//! Declared beside the button that opens it: a dialog is a layer on the window wherever it is
//! written, so it centres on the window and does not move when the page scrolls.

use super::super::*;
use super::demo_caption::DemoCaption;
use heca_grid_ui::component::View;

/// The dialog, open while `open` is; Cancel, Delete and a dismissal clear it.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct DeleteDialog {
    open: Signal<bool>,
}

impl View for DeleteDialog {
    fn render(&self) -> impl Component + 'static {
        let open = self.open;
        // The dialog's own answers: the fields write into them as the user edits.
        let name = signal(String::from("pane-1"));
        let close_column = signal(false);
        Dialog::new("Delete pane?")
            .open(open)
            // A RICH body — not just a message, but a Column holding a warning Label + real form
            // fields (Input + Select + Checkbox), proving the body is arbitrary composed content.
            // In `heca` any named value node in a `ViewNode` body (Input/Toggle/Checkbox/Select)
            // marshals its value into `ModalResult::Action.data`. The Select is an
            // OVERLAY-IN-OVERLAY: its open list must composite ABOVE the dialog's action buttons (a
            // deeper scene segment) and capture hover/wheel/keys over them — not show through or
            // fall through. SCROLLABLE body: the panel takes the dialog's own size from the theme,
            // and the body holds more than the window can show, so the `ScrollRegion` around it
            // overflows and scrolls. Note what the caller does NOT have to say: the body fills the
            // panel width and takes the leftover height on its own, so the title and the action row
            // stay put while it scrolls. The nested Select above still has to composite ABOVE the
            // buttons even while the body is scrolled.
            .body(
                ScrollRegion::new()
                    .child(Label::new("This action cannot be undone."))
                    .child(
                        Flex::column()
                            .gap(Spacing::S1)
                            .child(DemoCaption::new("Confirm name"))
                            .child(Input::new().value(name)),
                    )
                    .child(
                        Flex::column()
                            .gap(Spacing::S1)
                            .child(DemoCaption::new("Archive target"))
                            .child(
                                Select::from(["SCRATCHPAD", "WORKSPACE 01", "TRASH"])
                                    .default_value("TRASH")
                                    .on_change(|v| println!("[showcase] select -> {v}")),
                            ),
                    )
                    .child(
                        Checkbox::new()
                            .value(close_column)
                            .label("Also close its column"),
                    )
                    .child(DemoCaption::new("Affected panes"))
                    // Longer than any window: the body scrolls because of what it holds.
                    .child(
                        [
                            "zsh",
                            "nvim",
                            "cargo watch",
                            "lazygit",
                            "htop",
                            "docker logs",
                            "tail -f",
                            "psql",
                            "redis-cli",
                            "k9s",
                            "make",
                            "python",
                            "node",
                            "ssh",
                            "less",
                            "man",
                            "git log",
                            "top",
                            "watch",
                            "fzf",
                            "ranger",
                            "btop",
                            "journalctl",
                            "irb",
                        ]
                        .iter()
                        .enumerate()
                        .map(|(n, program)| Label::new(format!("· pane-{}  ({program})", n + 1)))
                        .collect::<Vec<_>>(),
                    ),
            )
            .action(Button::secondary("Cancel").on_click(move |_| {
                println!("[showcase] dialog cancelled");
                open.set(false);
            }))
            .action(Button::destructive("Delete").on_click(move |_| {
                println!(
                    "[showcase] dialog: {} deleted (close its column: {})",
                    name.get_untracked(),
                    close_column.get_untracked()
                );
                open.set(false);
            }))
            .on_dismiss(move || open.set(false))
    }
}
