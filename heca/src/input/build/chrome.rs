//! Actions on what is drawn around the panes: containers, docks, layers, the palette, search history, overlays, regions, notifications.

use super::{get_enum, get_enum_or_default, get_optional, get_string, get_u64};
use crate::input::WmAction;

pub(super) fn build_chrome(
    name: &str,
    args: &std::collections::HashMap<String, String>,
) -> Option<WmAction> {
    match name {
        "cursor_to" => Some(WmAction::CursorTo {
            mount: args.get("mount")?.clone(),
            key: args.get("key")?.clone(),
        }),
        "notification_dismiss_one" => Some(WmAction::NotificationDismissOne {
            notification_id: get_u64(args, "id")?,
        }),
        "notification_action_relay" => Some(WmAction::NotificationActionRelay {
            notification_id: get_u64(args, "id")?,
            key: get_string(args, "key")?,
        }),
        "chrome.container.move_to_region" => Some(WmAction::MoveContainerToRegion {
            container_id: get_string(args, "container_id")?,
            region: get_enum(args, "region")?,
        }),
        // `bar.add` and `bar.move` say the same thing — an item, a part of a bar, a place and a share
        // — so they build the same action; `bar.move` simply requires the place.
        "bar.add" | "bar.move" => Some(WmAction::PlaceBarItem {
            id: get_string(args, "id")?,
            bar: get_enum(args, "bar")?,
            side: get_enum(args, "side")?,
            order: get_optional(args, "order")?,
            flex: get_optional(args, "flex")?,
        }),
        "bar.remove" => Some(WmAction::HideBarItem {
            id: get_string(args, "id")?,
        }),
        // Conveniences over move_to_region with the region fixed: what a menu item or a keybinding
        // ("send this container to the right sidebar") actually wants to say.
        "chrome.container.move_left_sidebar" => Some(WmAction::MoveContainerToRegion {
            container_id: get_string(args, "container_id")?,
            region: crate::chrome::RegionId::LeftSidebar,
        }),
        "chrome.container.move_right_sidebar" => Some(WmAction::MoveContainerToRegion {
            container_id: get_string(args, "container_id")?,
            region: crate::chrome::RegionId::RightSidebar,
        }),
        // `before_id` is OPTIONAL: omitting it moves the container to the END of its region.
        "chrome.container.reorder_before" => Some(WmAction::ReorderContainerBefore {
            container_id: get_string(args, "container_id")?,
            before_id: get_string(args, "before_id"),
        }),
        "chrome.container.reorder_after" => Some(WmAction::ReorderContainerAfter {
            container_id: get_string(args, "container_id")?,
            after_id: get_string(args, "after_id")?,
        }),
        // `container_id` is optional: a bare key folds the dock that holds the keyboard.
        "chrome.container.toggle_collapsed" => Some(WmAction::ToggleContainerCollapsed {
            container_id: get_string(args, "container_id"),
        }),
        // `container_id` is optional: a key in the resize mode means the dock that holds the keyboard.
        "chrome.container.resize" => Some(WmAction::ResizeContainer {
            container_id: get_string(args, "container_id"),
            by: super::get_f64(args, "by")?,
        }),
        // `dock` is OPTIONAL, which is what makes one action serve both doors: a keybinding cannot
        // name a container, so a bare binding picks one by letter; a caller that knows which dock it
        // wants says so and skips the pick. An action with a *required* argument could not be bound
        // bare at all.
        // `view` is optional: a bare key goes to the next view.
        "sidebar_pane_view" => Some(WmAction::SidebarPaneView {
            view: match args.get("view") {
                Some(name) => Some(name.parse().ok()?),
                None => None,
            },
        }),
        "focus_dock" => Some(WmAction::FocusDock {
            dock: get_string(args, "dock"),
        }),
        "toggle_dock" => Some(WmAction::ToggleDock {
            dock: get_string(args, "dock"),
        }),

        "show_layer" => Some(WmAction::ShowLayer {
            name: get_string(args, "name"),
            dock: get_string(args, "dock"),
            arguments: layer_arguments(args),
        }),
        "hide_layer" => Some(WmAction::HideLayer {
            name: get_string(args, "name"),
            dock: get_string(args, "dock"),
        }),
        "toggle_layer" => Some(WmAction::ToggleLayer {
            name: get_string(args, "name"),
            dock: get_string(args, "dock"),
            arguments: layer_arguments(args),
        }),

        // Both OPTIONAL, and they compose into one prefilled query — see the variant.
        "command_palette" => Some(WmAction::CommandPalette {
            mode: get_string(args, "mode"),
            query: get_string(args, "query"),
            ask: get_string(args, "action"),
            arguments: get_string(args, "arguments"),
        }),

        "clear_search_history" => Some(WmAction::ClearSearchHistory {
            scope: get_string(args, "scope"),
        }),
        "clear_search_ranking" => Some(WmAction::ClearSearchRanking {
            scope: get_string(args, "scope"),
        }),

        "submit_overlay" => Some(WmAction::SubmitOverlay {
            overlay: None,
            action: get_string(args, "action")?,
        }),
        "set_region_visible" => Some(WmAction::SetRegionVisible {
            region: get_enum(args, "region")?,
            visible: get_enum_or_default(args, "visible")?,
        }),

        _ => None,
    }
}

/// **The layer's own arguments**: everything a layer action was given besides which layer (`name`)
/// and which seating (`dock`), sorted by name so the same arguments compare equal however they were
/// written.
fn layer_arguments(args: &std::collections::HashMap<String, String>) -> Vec<(String, String)> {
    let mut own: Vec<(String, String)> = args
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "name" | "dock"))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    own.sort();
    own
}

#[cfg(test)]
mod tests {
    use super::super::resolve_action;
    use crate::input::WmAction;

    /// **Everything a layer action is given besides `name` and `dock` is the layer's own**, sorted,
    /// so the same arguments compare equal however they were written.
    #[test]
    fn a_layer_action_carries_the_layers_own_arguments() {
        let args = [
            ("name", "demo.chat"),
            ("room", "auth"),
            ("dock", "1"),
            ("from", "x"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let Some(WmAction::ToggleLayer {
            name, arguments, ..
        }) = resolve_action("toggle_layer", &args)
        else {
            panic!("toggle_layer resolves");
        };
        assert_eq!(name.as_deref(), Some("demo.chat"));
        assert_eq!(
            arguments,
            [
                ("from".to_string(), "x".to_string()),
                ("room".to_string(), "auth".to_string())
            ]
        );
    }
}
