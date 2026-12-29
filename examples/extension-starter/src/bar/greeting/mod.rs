use heca::{BarItem, ChromeCtx};
use heca_grid_ui::WidgetModel;
use heca_grid_ui::widgets::Label;

/// A line of text at the end of the top bar.
pub(super) struct Greeting;

impl BarItem for Greeting {
    fn id(&self) -> &str {
        "starter.greeting"
    }

    fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
        Label::new("starter").into()
    }
}
