use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Change {
    Modified,
    Added,
    Deleted,
}
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ChangeRow {
    name: &'static str,
    change: Change,
}
impl heca_grid_ui::component::View for ChangeRow {
    fn render(&self) -> impl Component {
        let (glyph, tone, badge) = match self.change {
            Change::Modified => (Glyph::GitBranch, Tone::Warning, Badge::warning("M")),
            Change::Added => (Glyph::Plus, Tone::Success, Badge::success("A")),
            Change::Deleted => (Glyph::Minus, Tone::Danger, Badge::danger("D")),
        };
        Row::new()
            .variant(RowVariant::List)
            .child(Icon::new(glyph).size(SizeStep::S5).content_tone(tone))
            .child(Label::new(self.name).grow(1.0))
            .child(badge)
    }
}
