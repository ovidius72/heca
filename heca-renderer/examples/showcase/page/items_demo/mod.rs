use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ItemsDemo {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for ItemsDemo {
    fn render(&self) -> impl Component {
        let theme = self.theme.as_ref();
        // The clicked row is current (accent bar), the rest are not: each row follows `selected`.
        let selected = signal(0usize);
        let row = move |i: usize, name: &str| {
            Row::new()
                .variant(RowVariant::List)
                .marker(ActiveMarker::Bar)
                .current(move || selected.get() == i)
                .on_click(move |_| selected.set(i))
                .child(Label::new(name).grow(1.0))
        };
        Pane::new()
            .gap(Spacing::Px)
            .background(theme.colors.surface)
            .child(
                Row::new()
                    .variant(RowVariant::List)
                    .marker(ActiveMarker::Bar)
                    .current(move || selected.get() == 0)
                    .on_click(move |_| selected.set(0))
                    .child(StatusDot::online())
                    .child(Label::new("DASHBOARD").grow(1.0)),
            )
            .child(row(1, "VIEW PROFILE").child(Tag::new("CMD P")))
            .child(row(2, "SETTINGS").child(Tag::new("CMD ,")))
            .child(
                Row::new()
                    .variant(RowVariant::List)
                    .child(Label::new("SYSTEM").muted(true).grow(1.0))
                    .child(Label::new(">").color(theme.colors.muted)),
            )
    }
}
