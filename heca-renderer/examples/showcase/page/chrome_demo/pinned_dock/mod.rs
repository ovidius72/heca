use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PinnedDock {
    mode: Signal<RegionMode>,
}

impl heca_grid_ui::component::View for PinnedDock {
    fn render(&self) -> impl Component {
        DockFrame::new("PINNED")
            .rail(self.mode, Glyph::Lock)
            .header(
                Flex::row()
                    .align("center")
                    .gap(Spacing::S1)
                    .child(Icon::new(Glyph::Lock))
                    .child(Label::new("PINNED").font_weight(FontWeight::Bold)),
            )
            .collapsible(false)
            .child(member_row::MemberRow::new("README.md"))
    }
}
