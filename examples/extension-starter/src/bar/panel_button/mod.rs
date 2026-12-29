use heca::{BarItem, ChromeCtx, Intent};
use heca_grid_ui::WidgetModel;
use heca_grid_ui::builders::EventExt;
use heca_grid_ui::widgets::Button;

/// A button at the start of the bottom bar that opens the starter's overlay.
pub(super) struct PanelButton;

impl BarItem for PanelButton {
    fn id(&self) -> &str {
        "starter.panel_button"
    }

    fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
        Button::from("Panel")
            .on_click(|ev| ev.dispatch(Intent::new("starter.toggle_panel")))
            .into()
    }
}
