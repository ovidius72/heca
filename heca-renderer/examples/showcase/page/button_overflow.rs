use super::*;

pub(super) fn build(cx: &DemoCx<'_>) -> Surface {
    let theme = cx.theme;

    Surface::new()
        .background(theme.colors.surface)
        .padding(Spacing::S1)
        .width(Length::HALF)
        .child(
            ButtonGroup::new()
                .size(WidgetSize::Small)
                .gap(Spacing::S0_5)
                .child(
                    Button::from("Split")
                        .icon(Glyph::Plus)
                        .on_click(|_| println!("[showcase] split")),
                )
                .child(
                    Button::from("Zoom")
                        .icon(Glyph::FrameCorners)
                        .on_click(|_| println!("[showcase] zoom")),
                )
                .child(
                    Button::from("Float")
                        .icon(Glyph::Sidebar)
                        .on_click(|_| println!("[showcase] float")),
                )
                .child(
                    Button::from("Close")
                        .icon(Glyph::Minus)
                        .on_click(|_| println!("[showcase] close")),
                ),
        )
}
