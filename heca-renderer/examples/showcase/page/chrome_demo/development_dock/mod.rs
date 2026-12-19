use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct DevelopmentDock {
    mode: Signal<RegionMode>,
}

impl heca_grid_ui::component::View for DevelopmentDock {
    fn render(&self) -> impl Component {
        DockFrame::new("Development")
            .variant(DockFrameVariant::Section)
            .rail(self.mode, Glyph::Folder)
            .header(
                Flex::row()
                    .align("center")
                    .gap(Spacing::S2)
                    .child(Icon::new(Glyph::Folder))
                    .child(Label::new("Development").grow(1.0)),
            )
            .header_actions(Badge::accent("2"))
            // Indenting the members is this caller's decision, written in its own content.
            .child(Flex::column().padding_left(Spacing::S4).child([
                member_row::MemberRow::new("alice"),
                member_row::MemberRow::new("bob"),
            ]))
    }
}
