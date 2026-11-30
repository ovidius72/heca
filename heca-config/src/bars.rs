//! **`[[bar_items]]` — where each bar item goes and in what order**, as the user says it.
//!
//! ```toml
//! [[bar_items]]
//! id = "status"                # the item's own name
//! location = "bar.bottom"      # bar.top | bar.bottom | none
//! side = "start"               # start | center | end
//! order = 1                    # lower first; ties keep the order the items were added in
//! flex = 2                     # twice the width of an item at 1
//! ```
//!
//! A bar item is added by code (`bars("top").start(|| WindowTitle::new("window_title"))`) or by a
//! program built on heca; this file only says **where** one goes, whether it is shown, and how much
//! of its part it takes. Every field is optional: what is not said is what the code that added the
//! item says. An id no item has does nothing.
//!
//! `location = "none"` hides the item without taking it out — its code still runs, so a later
//! reload can bring it back. `[[docks]] location = "bar.top" | "bar.bottom"` is **not** how a bar is
//! filled: the bars hold bar items, not docks, and a dock placed there is reported at load.

use serde::{Deserialize, Serialize};

/// One `[[bar_items]]` entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BarItemEntry {
    /// The item's own name (`"status"`, `"workspace_name"`, a plugin's).
    pub id: String,
    /// Where it goes: `"bar.top"`, `"bar.bottom"`, or `"none"` to leave it out. Unset: where the
    /// code that added it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Which part of its bar: `"start"`, `"center"`, `"end"`. Unset: the part the code chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// Where it sits among its part's items, as CSS `order`: lower first, ties as added. Unset:
    /// what the code says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    /// How much of its part's remaining width it takes, as CSS `flex: <n>`: `2` is twice an item
    /// at `1`, `0` is as wide as its content. Unset: what the code says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex: Option<f32>,
}

/// **The entry for one bar item**, by the item's own name. A name is the identity — there is no
/// kind/id pair, because a bar holds one item per name.
pub fn entry_for<'a>(items: &'a [BarItemEntry], id: &str) -> Option<&'a BarItemEntry> {
    items.iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_found_by_the_items_name() {
        let items = [
            BarItemEntry {
                id: "status".into(),
                location: Some("bar.bottom".into()),
                side: Some("start".into()),
                order: Some(1),
                flex: None,
            },
            BarItemEntry {
                id: "version".into(),
                ..Default::default()
            },
        ];
        assert_eq!(
            entry_for(&items, "status").unwrap().location.as_deref(),
            Some("bar.bottom")
        );
        assert!(entry_for(&items, "clock").is_none());
    }

    #[test]
    fn bar_items_read_as_a_list_of_tables() {
        let text = "[[bar_items]]\nid = \"status\"\nlocation = \"bar.bottom\"\nside = \"start\"\n\
                    order = 1\n\n[[bar_items]]\nid = \"version\"\nflex = 0.0\n";
        #[derive(Deserialize)]
        struct File {
            bar_items: Vec<BarItemEntry>,
        }
        let file: File = toml::from_str(text).unwrap();
        assert_eq!(file.bar_items.len(), 2);
        assert_eq!(file.bar_items[0].side.as_deref(), Some("start"));
        assert_eq!(file.bar_items[1].flex, Some(0.0));
    }
}
