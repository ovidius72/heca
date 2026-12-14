use super::*;

pub(super) fn build(_cx: &DemoCx<'_>) -> Flex {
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
