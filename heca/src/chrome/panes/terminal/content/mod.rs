//! The terminal's optional header and body, independent of the frame that hosts them.

use heca_grid_ui::widgets::Grid;

use crate::chrome::PaneHeader;

pub(crate) const HEADER_AREA: &str = "terminal-header";
pub(crate) const BODY_AREA: &str = "terminal-body";
const CONTENT_AREA: &str = "terminal-content";

mod layout;
pub(crate) use layout::layout;

/// A header is part of terminal content, never a special pane-frame slot.
pub(crate) fn compose(
    header: Option<PaneHeader>,
    body: impl heca_grid_ui::builders::IntoChildren,
) -> Grid {
    match header {
        Some(header) => {
            let grid = layout(Some(header.seat()), body);
            header.answer_props(grid)
        }
        None => layout(None, body),
    }
}

/// Update terminal data without teaching its generic enclosing frame about that data.
pub(crate) fn give_facts(
    frame: &mut dyn heca_grid_ui::Component,
    input: &crate::chrome::panes::pane_header::PaneHeaderInput,
) {
    if let Some(content) = heca_grid_ui::area_slot(frame.base_mut(), CONTENT_AREA) {
        crate::chrome::give_header_facts(content.as_mut(), input);
    }
}

#[cfg(test)]
mod tests {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::style::Length;
    use heca_grid_ui::widgets::{Pane, Surface};
    use heca_grid_ui::{LayoutEngine, Size, WidgetModel};

    /// **A pane is only its frame; the terminal keeps its own distance from it** — its own padding,
    /// so the grid the process is told is the pane less the header and the terminal's padding, and
    /// the first cell sits where the padding ends. The content adds no space round the header: the
    /// header keeps its own.
    #[test]
    fn the_header_and_the_terminal_each_hold_their_own_space_inside_a_bare_pane() {
        let theme = heca_grid_ui::Theme::default();
        let padding = f64::from(
            theme
                .colors
                .widgets
                .terminal
                .padding
                .resolve_in(16.0, &theme.colors),
        );
        let terminal = super::super::Terminal::unbound();
        terminal.set_content_padding(padding, padding, padding, padding);
        let header = WidgetModel::new(Surface::new().height(Length::Px(20.0)));
        let mut pane = Pane::new()
            .width(Length::Px(300.0))
            .height(Length::Px(200.0))
            .child(super::layout(
                Some(header),
                WidgetModel::new(terminal.clone()),
            ));
        LayoutEngine::new()
            .theme(&theme)
            .compute(&mut pane, Size::new(300.0, 200.0));
        let header_box = heca_grid_ui::area(&pane, super::HEADER_AREA)
            .expect("the header cell")
            .base()
            .bounds;
        // Inside the pane's border, which is part of the pane (`box-sizing: border-box`).
        let border = f64::from(heca_grid_ui::Component::base(&pane).border_width(&theme.colors));
        assert_eq!(
            (header_box.loc.x, header_box.loc.y, header_box.size.w),
            (border, border, 300.0 - 2.0 * border),
            "the content adds no space round the header"
        );
        let below_header = 20.0;
        let whole = heca_grid_ui::area(&pane, super::BODY_AREA)
            .expect("the body cell")
            .base()
            .bounds;
        assert_eq!(
            (whole.loc.x, whole.loc.y, whole.size.w),
            (border, border + below_header, 300.0 - 2.0 * border),
            "the terminal's box runs to the pane's frame: the pane adds no padding"
        );
        let grid = terminal.content_box().expect("laid out");
        assert_eq!(
            (grid.loc.x, grid.loc.y),
            (padding, padding),
            "the first cell is where the terminal's own padding ends"
        );
        assert_eq!(
            (grid.size.w, grid.size.h),
            (
                300.0 - 2.0 * border - 2.0 * padding,
                200.0 - 2.0 * border - below_header - 2.0 * padding
            ),
            "the process is told the terminal's inner box"
        );
    }
}
