use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct GridDemo {}

impl heca_grid_ui::component::View for GridDemo {
    fn render(&self) -> impl Component {
        Grid::new()
            .template_column("auto 1fr auto")
            .template_row("auto auto")
            .template_area(["icon title   status", "icon subtext ."])
            // Items sit at the TOP-LEFT of their cell by default (an explicit size has nothing
            // to stretch), so an Icon (h = font) and a Label (h = font × 1.4) would not share a
            // centre line. `align` is the vertical knob — the icon then centres across the two
            // rows it spans, and the status dot centres against the title.
            .align("center")
            // A leading icon spans both text rows, so it is sized to them (a body-size glyph
            // centred over two lines just floats in the gutter between them).
            .child(Icon::new(Glyph::Terminal).size(SizeStep::S6).area("icon"))
            .child(
                Label::new("zsh")
                    .font_weight(FontWeight::Bold)
                    .area("title"),
            )
            // …and `justify_self` is the horizontal one, per item: pin the dot to the right edge
            // of its cell instead of letting it stretch across the column.
            .child(StatusDot::online().justify_self("end").area("status"))
            .child(
                Label::new("~/projects/heca")
                    .content_tone(Tone::Muted)
                    .area("subtext"),
            )
            .gap(Spacing::S2)
    }
}
