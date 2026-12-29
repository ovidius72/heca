//! **Actions** — the one way anything changes. An action has a name (`starter.toggle_panel`), and
//! the same name is reachable from the palette, a key (`config/keybindings.default.toml`), a button
//! (`.on_click(|ev| ev.dispatch(Intent::new("starter.toggle_panel")))`) and a script
//! (`heca rpc starter.toggle_panel`).

use heca::ActionCategory;
use heca_grid_ui::Handled;
use heca_grid_ui::widgets::Glyph;

/// The overlay this extension opens — `overlay/mod.rs` registers it under this name.
pub const PANEL: &str = "starter.panel";

pub fn register(starter: &heca::Extension) {
    // Its handler only asks for other actions: they go out the same door a key press does.
    starter
        .action("toggle_panel")
        .label("Starter panel")
        .description("Open or close the starter's overlay.")
        .icon(Glyph::Plus)
        .category(ActionCategory::Chrome)
        .run(|cx, _| {
            cx.dispatch("toggle_layer", name_arg(PANEL));
            Handled::Yes
        });
}

/// `name=<layer>` — the argument `toggle_layer` takes.
pub fn name_arg(name: &str) -> heca::PropMap {
    let mut args = heca::PropMap::new();
    args.insert("name".into(), heca::PropValue::Text(name.into()));
    args
}
