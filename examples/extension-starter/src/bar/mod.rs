//! **Bar items** — things that sit in the one-line bars at the top and the bottom of the window. A
//! bar item is a name and what it builds; the bar owns its height, padding and alignment. Where it
//! sits is the user's choice (`[[bar_items]]` in `config.toml`); the lines in `register` are only
//! the default.

mod greeting;
mod panel_button;

use greeting::Greeting;
use heca::bars;
use panel_button::PanelButton;

pub fn register() {
    bars("bar.top").end(|| Greeting); // start | center | end
    bars("bar.bottom").start(|| PanelButton);
}
