//! Headless checks shared by the dock and the components it places.

use heca_grid_ui::prelude::*;
use heca_grid_ui::scene::TextCmd;
use heca_grid_ui::{DrawCommand, Size, Theme};
use heca_reactive::{Signal, SignalUpdate as _, signal};

/// Text drawn by one full frame, including layout and any pending live updates.
pub(crate) fn text_runs(root: &mut dyn Component, width: f64, theme: &Theme) -> Vec<TextCmd> {
    heca_grid_ui::testing::scene(root, Size::new(width, 200.0), theme)
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Text(t) if !t.text.is_empty() => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// One mounted line follows late reports and gives its space back when cleared.
pub(crate) fn assert_live_line<C: Component>(make: impl FnOnce(Signal<String>) -> C) {
    let value = signal(String::new());
    let column = || Flex::column().gap(Spacing::S2).child(Label::new("pane"));
    let mut alone = column();
    let mut row = column().child(make(value));
    let draw = |root: &mut Flex| text_runs(root, 300.0, &Theme::default());
    draw(&mut alone);
    let check_empty = |root: &mut Flex| {
        let runs = draw(root);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "pane");
        assert_eq!(
            root.base().bounds.size.h,
            alone.base().bounds.size.h,
            "no gap"
        );
    };
    check_empty(&mut row);
    for text in ["First", "Second"] {
        value.set(text.to_owned());
        let runs = draw(&mut row);
        assert!(runs.iter().any(|t| t.text == text), "{runs:?}");
    }
    value.set(String::new());
    check_empty(&mut row);
}
