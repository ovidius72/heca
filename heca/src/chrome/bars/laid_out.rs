//! **How tall each bar came out** — read from the laid-out window, so the window's division and a
//! bar can never disagree about where a bar ends.
//!
//! A bar is at least its configured height and grows when its content needs more (a larger UI
//! font), as CSS `min-height` does. The layout is the one that knows what the content needs, so
//! the height is read back from it after each frame's layout and the next division uses it —
//! nothing here computes a pixel.

use super::BarId;
use heca_grid_ui::Component;

/// The height each bar had in the last laid-out window; `0.0` for one that was not there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarsLaidOut {
    top: f32,
    bottom: f32,
}

impl BarsLaidOut {
    /// How tall `bar` came out.
    pub fn height(&self, bar: BarId) -> f32 {
        match bar {
            BarId::Top => self.top,
            BarId::Bottom => self.bottom,
        }
    }

    /// **Read both bars' heights from the laid-out `root`** — each bar is the part named after it
    /// ([`BarId::as_str`]). Whether either changed, so the caller lays the window out again.
    pub fn read(&mut self, root: &dyn Component) -> bool {
        let of = |bar: BarId| {
            heca_grid_ui::component::area(root, bar.as_str())
                .map_or(0.0, |part| part.base().bounds.size.h as f32)
        };
        let now = Self {
            top: of(BarId::Top),
            bottom: of(BarId::Bottom),
        };
        let changed = now != *self;
        *self = now;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_grid_ui::builders::{LayoutExt as _, Parent as _, PlaceExt as _};
    use heca_grid_ui::widgets::Flex;

    /// **A bar's height is read from where it came out, and a change is said once** — a top bar
    /// laid out 40 tall reads 40, a bar that is not there reads 0, and reading the same window
    /// again changes nothing.
    #[test]
    fn a_bar_reads_as_tall_as_it_was_laid_out() {
        let mut root = Flex::column().child(
            Flex::row()
                .min_height(32.0)
                .height(40.0)
                .area(BarId::Top.as_str()),
        );
        heca_grid_ui::LayoutEngine::new()
            .compute(&mut root, heca_core::layout::Size::new(800.0, 600.0));
        let mut bars = BarsLaidOut::default();
        assert!(bars.read(&root), "the first reading is a change");
        assert_eq!(bars.height(BarId::Top), 40.0);
        assert_eq!(bars.height(BarId::Bottom), 0.0, "no bottom bar");
        assert!(!bars.read(&root), "the same window again changes nothing");
    }
}
