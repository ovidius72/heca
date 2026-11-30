//! **What a bar item is** — the interface a bar holds, and the two placement words every item
//! speaks.
//!
//! An item is anything that can sit in a one-line bar: a title, a workspace name, a status line,
//! a row of dots, a plugin's clock. The bar knows **nothing** about what it is. It asks an item for
//! its name, builds it, and lays it out — nothing else.
//!
//! ```ignore
//! struct Clock { id: String }
//!
//! impl BarItem for Clock {
//!     fn id(&self) -> &str { &self.id }
//!     fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
//!         Label::new("").text(cx.state().clock()).into()
//!     }
//! }
//! ```
//!
//! An item is **built with the same context a dock gets** — [`ChromeCtx`]: `state()`, `on(name, ..)`,
//! `theme()`, `emit_intent()`, `action_catalog()`. So it reads app state without capturing an
//! `App`, and never sees `&AppState` (a component that needs a window cannot be tested). An item
//! that shows a value binds the selector's signal, so it follows a change in place; nothing is
//! pushed into it and the host wires nothing.
//!
//! **What the bar owns, and the item does not:** the part it sits in, the row's height, padding,
//! alignment and clipping. An item that wrote its own height would stop the bar being a bar.

use std::str::FromStr;

use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::order::Order;

/// **A bar item** — a name, the content it builds, and (optionally) where it sits and how much
/// room it takes.
///
/// Shaped like [`Provider`](crate::providers::Provider)'s build seam, **not** `Provider` itself: a
/// bar item has no region set, no title and no collapse, and a dock cannot be put in a bar (a
/// compile error, for plugins too).
pub trait BarItem {
    /// The item's own name — what config, RPC and a picker address. Stable across rebuilds.
    fn id(&self) -> &str;

    /// **Build the content** for this frame's bar, from the shared context.
    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel;

    /// Where it sits among its part's items, as CSS `order`. Unset: as added, at `0`.
    fn order(&self) -> Option<Order> {
        None
    }

    /// How much of its part's remaining width it takes, as CSS `flex`. Unset: content-sized.
    fn flex(&self) -> Option<f32> {
        None
    }
}

/// **Which bar** — the top or the bottom one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarId {
    Top,
    Bottom,
}

impl BarId {
    /// Both bars, in the order the window stacks them.
    pub const ALL: [BarId; 2] = [BarId::Top, BarId::Bottom];

    /// The spelling config, RPC and the door share: `"bar.top"` / `"bar.bottom"`.
    pub fn as_str(self) -> &'static str {
        match self {
            BarId::Top => "bar.top",
            BarId::Bottom => "bar.bottom",
        }
    }
}

/// The spellings every surface accepts for a bar, listed once beside the parser that reads them.
impl crate::args::EnumArg for BarId {
    const VALUES: &'static [&'static str] = &[
        "bar.top",
        "top-bar",
        "top",
        "bar.bottom",
        "bottom-bar",
        "bottom",
    ];
}

impl std::fmt::Display for BarId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// **The one parser** for a bar's name — `"bar.top"`, `"top-bar"`, `"top"`, and the bottom
/// equivalents, so config, RPC and the door cannot disagree about what a bar is called.
impl FromStr for BarId {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "bar.top" | "top-bar" | "top" => Ok(BarId::Top),
            "bar.bottom" | "bottom-bar" | "bottom" => Ok(BarId::Bottom),
            _ => Err(()),
        }
    }
}

/// **Which part of a bar** an item sits in — its left, middle or right, as CSS
/// `justify-content: start | center | end`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BarSide {
    /// The left edge.
    #[default]
    Start,
    /// The middle, centred in the whole bar.
    Center,
    /// The right edge.
    End,
}

impl BarSide {
    /// Every part, left to right.
    pub const ALL: [BarSide; 3] = [BarSide::Start, BarSide::Center, BarSide::End];

    /// The spelling config, RPC and the door share.
    pub fn as_str(self) -> &'static str {
        match self {
            BarSide::Start => "start",
            BarSide::Center => "center",
            BarSide::End => "end",
        }
    }
}

/// The spellings every surface accepts for a part of a bar, listed once beside the parser.
impl crate::args::EnumArg for BarSide {
    const VALUES: &'static [&'static str] = &[
        "start", "left", "center", "centre", "middle", "end", "right",
    ];
}

impl std::fmt::Display for BarSide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BarSide {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "start" | "left" => Ok(BarSide::Start),
            "center" | "centre" | "middle" => Ok(BarSide::Center),
            "end" | "right" => Ok(BarSide::End),
            _ => Err(()),
        }
    }
}

/// **What whoever adds an item says about it** — where it sits and how much room it takes.
///
/// The item's own author says this on the item (`BarItem::order` / `BarItem::flex`), which is the
/// default. Whoever *places* an item they did not write says it here, and **the placer wins**.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarPlacement {
    /// CSS `order` — where it sits among its part's items. `None` ⇒ the item's own, else as added.
    pub order: Option<Order>,
    /// CSS `flex: <n>` — `n` parts of the part's remaining width. `None` ⇒ the item's own, else
    /// content-sized.
    pub flex: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_and_part_names_round_trip_through_one_parser() {
        for bar in BarId::ALL {
            assert_eq!(bar.as_str().parse::<BarId>(), Ok(bar));
        }
        assert_eq!("top".parse::<BarId>(), Ok(BarId::Top));
        assert_eq!("bottom-bar".parse::<BarId>(), Ok(BarId::Bottom));
        assert!("middle".parse::<BarId>().is_err());
        for side in BarSide::ALL {
            assert_eq!(side.as_str().parse::<BarSide>(), Ok(side));
        }
        assert_eq!("left".parse::<BarSide>(), Ok(BarSide::Start));
        assert_eq!("right".parse::<BarSide>(), Ok(BarSide::End));
        assert!("up".parse::<BarSide>().is_err());
    }
}
