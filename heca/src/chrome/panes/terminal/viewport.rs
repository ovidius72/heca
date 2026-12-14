//! **The terminal's scrollback controls** — the "N lines above" chip and the scrollbar.
//!
//! They are children of the [`Terminal`](super::Terminal), so they are placed by the layout, drawn
//! by the same walk that draws the terminal, and hear the pointer from the same tree. Nothing
//! outside positions, paints or routes them; the host only says what the viewport looks like
//! ([`Viewport`]) and what a click means ([`ScrollTarget`]).

use std::cell::RefCell;
use std::rc::Rc;

use super::input::Seams;
use heca_config::appearance::ScrollbarVisibility;
use heca_config::theme::ModifierKey;
use heca_grid_ui::builders::{EventExt, LayoutExt, PresenceExt};
use heca_grid_ui::style::Length;
use heca_grid_ui::widgets::{BadgeButton, ScrollBar};
use heca_reactive::{Signal, SignalGet};

/// **What a terminal's viewport looks like right now**, as plain data: how many rows it shows, how
/// many the backend keeps, how far up it is scrolled — and which of the two controls the user
/// asked to see.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Viewport {
    /// Rows on screen.
    pub rows: usize,
    /// Rows the backend retains, history and screen together.
    pub scrollback_rows: usize,
    /// Rows scrolled above the live bottom; `0` is the live bottom.
    pub offset: usize,
    pub scrollbar: ScrollbarVisibility,
    /// Whether the "N lines above" chip is wanted at all.
    pub badge: bool,
    /// One cell's size in logical pixels as the process has it — what turns a pointer position into
    /// a grid cell.
    pub cell: (f32, f32),
    /// The stable row at the top of the screen — what places a search match on it.
    pub top_stable_row: isize,
    /// How strongly a search match is highlighted, and the current one: the user's
    /// (`[appearance.terminal] search_match_alpha` / `search_current_match_alpha`), `0..=255`.
    pub match_alpha: u8,
    pub current_match_alpha: u8,
    /// The size a cell is meant to be before the box is divided exactly: the font's own. What the
    /// grid the terminal asks for is fitted from.
    pub nominal_cell: (f32, f32),
    /// The held key that makes a press on the terminal the window's (a pane move) and a click on a
    /// link open it — the user's interactive-move modifier.
    pub open_link_modifier: ModifierKey,
}

impl Viewport {
    fn at_bottom(&self) -> bool {
        self.offset == 0
    }

    fn scrollable(&self) -> bool {
        self.scrollback_rows > self.rows
    }

    /// How far the thumb is from the top, in rows: the bar counts down from the oldest line, the
    /// backend counts up from the live bottom.
    fn offset_from_top(&self) -> f32 {
        let max = self.scrollback_rows.saturating_sub(self.rows);
        max.saturating_sub(self.offset) as f32
    }

    fn scrollbar_shown(&self) -> bool {
        match self.scrollbar {
            ScrollbarVisibility::Always => self.scrollable(),
            ScrollbarVisibility::WhenNeeded => self.scrollable() && !self.at_bottom(),
            ScrollbarVisibility::Never => false,
        }
    }

    fn badge_shown(&self) -> bool {
        self.badge && !self.at_bottom()
    }
}

/// **Which terminal the scrollback controls scroll** — and the pane to focus first, if one owns it.
/// The controls name their actions from this; nothing is handed in to send them.
pub(crate) struct ScrollTarget {
    pub pane: Option<heca_core::layout::PaneId>,
    pub terminal: super::TerminalId,
}

impl ScrollTarget {
    /// The chip was clicked: back to the live bottom, after focusing the pane.
    fn to_bottom(&self) -> Vec<crate::chrome::Intent> {
        self.after_focus(
            crate::chrome::Intent::new("scroll_to_bottom").arg("terminal", self.terminal_arg()),
        )
    }

    /// The thumb moved: scroll to `rows` above the live bottom, after focusing the pane.
    fn to_offset(&self, rows: usize) -> Vec<crate::chrome::Intent> {
        self.after_focus(
            crate::chrome::Intent::new("scroll_to_offset")
                .arg("rows", crate::chrome::PropValue::Int(rows as i64))
                .arg("terminal", self.terminal_arg()),
        )
    }

    fn terminal_arg(&self) -> crate::chrome::PropValue {
        crate::chrome::PropValue::Int(self.terminal.0 as i64)
    }

    /// `then`, preceded by focusing the owning pane, if there is one — so the scroll is of the
    /// terminal the user is now on.
    fn after_focus(&self, then: crate::chrome::Intent) -> Vec<crate::chrome::Intent> {
        let focus = self.pane.map(|pane| {
            crate::chrome::Intent::new("focus_pane")
                .arg("pane_id", crate::chrome::PropValue::Int(pane.0 as i64))
        });
        focus.into_iter().chain([then]).collect()
    }
}

/// Where a terminal keeps what a click means, shared by every node placed for it.
pub(super) type IntentSlot = Rc<RefCell<Option<Seams>>>;

/// "1 line above" / "N lines above".
pub(super) fn lines_above(lines: usize) -> String {
    if lines == 1 {
        "1 line above".to_string()
    } else {
        format!("{lines} lines above")
    }
}

/// The thumb's distance from the top, back to rows above the live bottom.
pub(super) fn rows_above(content: f32, viewport: f32, offset_from_top: f64) -> usize {
    let max = (content - viewport).max(0.0) as f64;
    (max - offset_from_top).round().clamp(0.0, max) as usize
}

/// **The scrollback controls** — the scrollbar and the "N lines above" chip — following the
/// terminal's `viewport`, the one value every node placed for the terminal reads. Nothing is pushed
/// into them: they show what the viewport says, and a drag or a click sends the terminal's scroll
/// intents; the terminal scrolls, and the viewport it then shows moves them.
///
/// Returned to sit under the terminal, which lays them out: the bar flows to its right edge at its
/// full height, and the chip is taken out of the flow and left at the container's own top-right
/// corner — a layout, not a measurement.
pub(super) fn controls(
    intents: &IntentSlot,
    viewport: Signal<Option<Viewport>>,
) -> [heca_grid_ui::WidgetModel; 2] {
    let shown = move |read: fn(&Viewport) -> bool| move || viewport.get().is_some_and(|v| read(&v));
    let rows = move |read: fn(&Viewport) -> f32| move || viewport.get().map_or(0.0, |v| read(&v));
    let to_bottom = intents.clone();
    // A small chip over the text: its text takes the caption step, not the terminal's font.
    let badge = BadgeButton::accent(move || {
        viewport
            .get()
            .map_or_else(String::new, |v| lines_above(v.offset))
    })
    .visible(shown(Viewport::badge_shown))
    .size(heca_grid_ui::style::WidgetSize::Caption)
    .on_click(move |ev| {
        if let Some(i) = to_bottom.borrow().as_ref() {
            for intent in i.scroll.to_bottom() {
                ev.dispatch(intent);
            }
        }
    })
    // Out of the flow, with every edge left to the container: it lands where a lone child would,
    // which for a row that ends at the right is the right edge, at the top.
    .at_rect(Length::Auto, Length::Auto, Length::Auto, Length::Auto);

    let to_offset = intents.clone();
    let bar = ScrollBar::new()
        .visible(shown(Viewport::scrollbar_shown))
        .scroll_height(rows(|v| v.scrollback_rows as f32))
        .client_height(rows(|v| v.rows as f32))
        // The terminal's offset, shown: a drag asks the terminal to scroll, and the thumb follows
        // the viewport the terminal then shows.
        .value(rows(Viewport::offset_from_top))
        .on_change(move |top: f32| {
            let Some(v) = viewport.get_untracked() else {
                return;
            };
            if let Some(i) = to_offset.borrow().as_ref() {
                // Handed the thumb's position, not the event, so it sends — to the same place.
                let rows = rows_above(v.scrollback_rows as f32, v.rows as f32, f64::from(top));
                for intent in i.scroll.to_offset(rows) {
                    heca_grid_ui::intent::send(intent);
                }
            }
        })
        .height(Length::FULL);
    [
        heca_grid_ui::WidgetModel::new(bar),
        heca_grid_ui::WidgetModel::new(badge),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(offset: usize, mode: ScrollbarVisibility) -> Viewport {
        Viewport {
            rows: 24,
            scrollback_rows: 124,
            offset,
            scrollbar: mode,
            badge: true,
            cell: (8.0, 16.0),
            top_stable_row: 0,
            match_alpha: 64,
            current_match_alpha: 150,
            nominal_cell: (8.0, 16.0),
            open_link_modifier: ModifierKey::Super,
        }
    }

    #[test]
    fn the_chip_counts_lines_the_way_it_reads() {
        assert_eq!(lines_above(1), "1 line above");
        assert_eq!(lines_above(40), "40 lines above");
    }

    #[test]
    fn the_thumb_counts_down_from_the_oldest_line() {
        // At the live bottom the thumb is at the bottom of the track: all 100 rows of history up.
        assert_eq!(at(0, ScrollbarVisibility::Always).offset_from_top(), 100.0);
        assert_eq!(at(100, ScrollbarVisibility::Always).offset_from_top(), 0.0);
    }

    #[test]
    fn the_thumb_position_comes_back_as_rows_above_the_bottom() {
        for offset in [0, 1, 37, 100] {
            let v = at(offset, ScrollbarVisibility::Always);
            assert_eq!(rows_above(124.0, 24.0, v.offset_from_top() as f64), offset);
        }
        assert_eq!(rows_above(124.0, 24.0, -5.0), 100, "past the top clamps");
        assert_eq!(rows_above(124.0, 24.0, 500.0), 0, "past the bottom clamps");
    }

    #[test]
    fn each_mode_shows_the_bar_when_it_says() {
        use ScrollbarVisibility::*;
        assert!(at(0, Always).scrollbar_shown());
        assert!(!at(0, WhenNeeded).scrollbar_shown());
        assert!(at(5, WhenNeeded).scrollbar_shown());
        assert!(!at(5, Never).scrollbar_shown());
        let mut nothing_to_scroll = at(0, Always);
        nothing_to_scroll.scrollback_rows = 24;
        assert!(!nothing_to_scroll.scrollbar_shown());
    }

    #[test]
    fn the_chip_shows_only_while_scrolled_up_and_wanted() {
        assert!(!at(0, ScrollbarVisibility::Always).badge_shown());
        assert!(at(3, ScrollbarVisibility::Always).badge_shown());
        let mut off = at(3, ScrollbarVisibility::Always);
        off.badge = false;
        assert!(!off.badge_shown());
    }
}
