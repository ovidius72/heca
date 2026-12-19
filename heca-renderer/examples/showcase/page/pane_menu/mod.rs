//! The page-level menu, shown when no nearer widget declares one.
use super::*;

pub(super) fn pane_menu() -> ContextMenu {
    ContextMenu::new("showcase.pane")
        .child(
            Menu::new("Pane", "What you can do with this pane")
                .child(
                    MenuItem::new()
                        .label("Rename")
                        .icon(Glyph::NotePencil)
                        .on_click(|| println!("[showcase] rename"))
                        .key('r')
                        .shortcut(display_shortcut("prefix+$")),
                )
                .child(
                    MenuItem::new()
                        .label("Move to workspace")
                        .icon(Glyph::ArrowRight)
                        .on_click(|| println!("[showcase] → workspace"))
                        .key('w'),
                )
                .child(
                    MenuItem::new()
                        .label("Move to column")
                        .icon(Glyph::SquareSplitVertical)
                        .on_click(|| println!("[showcase] → column"))
                        .key('c'),
                )
                .child(
                    MenuItem::new()
                        .label("Duplicate")
                        .icon(Glyph::Cards)
                        .on_click(|| println!("[showcase] duplicate"))
                        .key('d')
                        .enabled(false),
                )
                .child(
                    MenuItem::new()
                        .child(|| {
                            Flex::row()
                                .gap(Spacing::S3)
                                .align("center")
                                .child(Icon::new(Glyph::FolderSimpleMinus))
                                .child(Label::new("Close"))
                                .child(Badge::new("⌫"))
                        })
                        .on_click(|| println!("[showcase] close"))
                        .key('x')
                        .danger(true)
                        .shortcut(display_shortcut("prefix+x")),
                ),
        )
        // Fired only on Esc / outside-click (a dismissal, not a selection) — the host wires this
        // to its overlay-close path (in `heca`, emit `CloseOverlay`).
        .on_dismiss(|| println!("[showcase] menu dismissed"))
}
