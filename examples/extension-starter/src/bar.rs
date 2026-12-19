//! **Bar items** — things that sit in the one-line bars at the top and the bottom of the window. A
//! bar item is a name and what it builds; the bar owns its height, padding and alignment. Where it
//! sits is the user's choice (`[[bar_items]]` in `config.toml`); the lines in `register` are only
//! the default.

use heca::{BarItem, ChromeCtx, Intent, bars};
use heca_grid_ui::WidgetModel;
use heca_grid_ui::builders::EventExt;
use heca_grid_ui::widgets::{Button, Label};

pub fn register() {
    bars("bar.top").end(|| Greeting); // start | center | end
    bars("bar.bottom").start(|| PanelButton);
}

/// A line of text at the end of the top bar.
struct Greeting;

impl BarItem for Greeting {
    fn id(&self) -> &str {
        "starter.greeting"
    }

    fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
        Label::new("starter").into()
    }
}

/// A button at the start of the bottom bar that opens the starter's overlay.
struct PanelButton;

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
