use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct CheckboxDemo {}

impl heca_grid_ui::component::View for CheckboxDemo {
    fn render(&self) -> impl Component {
        let report = |checked: bool| println!("[showcase] checkbox -> {checked}");
        Flex::row()
            .gap(Spacing::S6)
            .align("center")
            .child(
                Checkbox::new()
                    .default_value(true)
                    .label("ENCRYPT")
                    .on_change(report),
            )
            .child(Checkbox::new().label("VERBOSE").on_change(report))
            .child(
                Checkbox::new()
                    .value(true)
                    .label("READ-ONLY")
                    .disabled(true),
            )
            .child(
                Checkbox::new()
                    .label("LABEL LEFT")
                    .label_side(LabelSide::Left)
                    .on_change(report),
            )
    }
}
