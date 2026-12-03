//! **The box a terminal is cut to.**

/// **The part of the box `x, y, w, h` (logical px) that is on screen, in physical px** — `None`
/// when none of it is. `None` is **nothing to draw**, never "unclipped": a caller that has `None`
/// draws nothing. Handed to a renderer as "no clip", it drew a terminal's caret over whatever
/// covered the terminal — a column scrolled under the sidebar left its caret on the sidebar.
pub(crate) fn pane_scissor_rect(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scale_factor: f64,
    physical_size: winit::dpi::PhysicalSize<u32>,
) -> Option<(u32, u32, u32, u32)> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }

    let scale = scale_factor as f32;
    let left = (x.max(0.0) * scale).floor() as u32;
    let top = (y.max(0.0) * scale).floor() as u32;
    let right = ((x + w).max(0.0) * scale).ceil() as u32;
    let bottom = ((y + h).max(0.0) * scale).ceil() as u32;

    let clipped_left = left.min(physical_size.width);
    let clipped_top = top.min(physical_size.height);
    let clipped_right = right.min(physical_size.width);
    let clipped_bottom = bottom.min(physical_size.height);
    let clipped_width = clipped_right.saturating_sub(clipped_left);
    let clipped_height = clipped_bottom.saturating_sub(clipped_top);

    if clipped_width == 0 || clipped_height == 0 {
        return None;
    }

    Some((clipped_left, clipped_top, clipped_width, clipped_height))
}

#[cfg(test)]
mod tests {
    use super::pane_scissor_rect;

    const WINDOW: winit::dpi::PhysicalSize<u32> = winit::dpi::PhysicalSize::new(800, 600);

    /// A box past the window's edge, or with no size, shows nothing — `None`, never a clip that
    /// lets everything through.
    #[test]
    fn a_box_that_shows_nowhere_has_no_scissor() {
        assert_eq!(
            pane_scissor_rect(900.0, 10.0, 100.0, 50.0, 1.0, WINDOW),
            None
        );
        assert_eq!(pane_scissor_rect(10.0, 10.0, 100.0, 0.0, 1.0, WINDOW), None);
    }

    /// A box on screen is cut to the window.
    #[test]
    fn a_box_on_screen_is_cut_to_the_window() {
        assert_eq!(
            pane_scissor_rect(700.0, 10.0, 200.0, 50.0, 1.0, WINDOW),
            Some((700, 10, 100, 50)),
        );
    }
}
