use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct TooltipsDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for TooltipsDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        Flex::row()
            .gap(Spacing::S2)
            .align("center")
            // **The tooltip is a property of the button**, not a box around it — one builder,
            // on every widget. This row used to wrap each button in a `Tooltip`, which is the
            // noise the property removed.
            .child(
                IconButton::new(
                    Icon::new(Glyph::Search)
                        .color(theme.colors.foreground)
                        .size(SizeStep::S5),
                )
                .on_click(|_| println!("[showcase] search"))
                .tooltip("Search"),
            )
            .child(
                IconButton::new(
                    Icon::new(Glyph::Gear)
                        .color(theme.colors.foreground)
                        .size(SizeStep::S5),
                )
                .on_click(|_| println!("[showcase] settings"))
                .tooltip("Settings"),
            )
            .child(
                IconButton::new(
                    Icon::new(Glyph::Plus)
                        .color(theme.colors.foreground)
                        .size(SizeStep::S5),
                )
                .on_click(|_| println!("[showcase] add"))
                .tooltip("New pane"),
            )
            // `.active(true)`: held-on (toggled) status — a persistent tone-tinted
            // frame, like the in-pane zoom/float buttons when engaged.
            .child(Tooltip::new(
                IconButton::new(
                    Icon::new(Glyph::FrameCorners)
                        .color(theme.colors.foreground)
                        .size(SizeStep::S5),
                )
                .current(true)
                .on_click(|_| println!("[showcase] unzoom")),
                "Zoom (active)",
            ))
            // `WidgetSize::Header`: the emphasized variant for pane/info-bar action
            // buttons — the glyph out-sizes the body text and the button self-sizes
            // from the variant (no explicit icon px), so the whole cluster scales
            // with the bar font. This is exactly what the in-pane header buttons use.
            .child(Tooltip::new(
                IconButton::new(Icon::new(Glyph::Plus).color(theme.colors.foreground))
                    .size(WidgetSize::Header)
                    .on_click(|_| println!("[showcase] header add")),
                "Header size",
            ))
            // Words with a line break are two lines, inside the bubble.
            .child(Button::from("Two lines").tooltip("zsh\npane-1"))
            // The same door takes a widget: a segmented tag inside the bubble.
            .child(
                Button::from("A tag").tooltip(
                    Tag::new("claude")
                        .segment_text("opus")
                        .segment_text("~/projects/heca"),
                ),
            )
            .child(
                Tooltip::new(
                    IconButton::new(
                        Icon::new(Glyph::Close)
                            .color(theme.colors.danger)
                            .size(SizeStep::S5),
                    )
                    .accent(theme.colors.danger)
                    .on_click(|_| println!("[showcase] close")),
                    "Close",
                )
                .side(TooltipSide::Bottom),
            )
    }
}
