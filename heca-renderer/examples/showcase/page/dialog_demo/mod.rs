use super::animated_surface::AnimatedSurface;
use super::delete_dialog::DeleteDialog;
use super::*;

/// The two buttons, each with the layer it opens declared beside it — the layers are on the
/// window wherever they are written.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct DialogDemo {}

impl heca_grid_ui::component::View for DialogDemo {
    fn render(&self) -> impl Component {
        let dialog_open = signal(false);
        let surface_open = signal(false);
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            .child(
                Button::destructive("DELETE PANE (DIALOG)…")
                    .on_click(move |_| dialog_open.set(true)),
            )
            // The bare animated `Overlay` — one builder, `.animation(..)`, and nothing else
            // wired: no registry, no id, no host pass.
            .child(Button::secondary("ANIMATED SURFACE…").on_click(move |_| surface_open.set(true)))
            .child(DeleteDialog::new(dialog_open))
            .child(AnimatedSurface::new(surface_open))
    }
}
