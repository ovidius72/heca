//! **Drawing one terminal where the scene put it**: its retained texture, or a full render for a
//! terminal with none yet.

mod selection;

use crate::app::terminal_host::TerminalMount;
use crate::app::terminal_render::layers::{
    blit_retained_terminal_layer, queue_terminal_dynamic_overlays,
};
use crate::app::terminal_render::{TerminalRenderState, pane_scissor_rect, rect_to_text_box};
use crate::app_state::{AppState, InputMode};
use heca_core::layout::Rectangle;
use heca_renderer::primitive::PrimitiveRenderer;
use heca_renderer::terminal::{
    HyperlinkDecor, SelectionOverlay, TerminalFontFamilies, TerminalRenderer, TerminalStyle,
};
use heca_renderer::text::TextRenderer;
use selection::selection_overlay_for_terminal;

/// Project the terminal font-family group from config into the renderer's
/// per-style family slots. The renderer stays config-free; this is the app-side
/// bridge. Takes the whole `FontFamilies` so the `normal` slot can be resolved
/// with the **terminal** embedded fallback (`terminal_normal()`), not the UI
/// fallback — omitting `[font.family.terminal].normal` keeps Maple Mono, not
/// Geist Mono. Borrows from `families` so the returned slots live as long as it.
pub(crate) fn terminal_font_families_from(
    families: &heca_config::font::FontFamilies,
) -> TerminalFontFamilies<'_> {
    let tf = &families.terminal;
    TerminalFontFamilies {
        normal: families.terminal_normal(),
        bold: tf.bold.as_deref(),
        italic: tf.italic.as_deref(),
        bold_italic: tf.bold_italic.as_deref(),
    }
}

/// Map the config hyperlink decoration onto the renderer's enum.
pub(crate) fn hyperlink_decor_from(
    style: heca_config::appearance::HyperlinkStyle,
) -> HyperlinkDecor {
    use heca_config::appearance::HyperlinkStyle as S;
    match style {
        S::None => HyperlinkDecor::None,
        S::Color => HyperlinkDecor::Color,
        S::Underline => HyperlinkDecor::Underline,
        S::Undercurl => HyperlinkDecor::Undercurl,
    }
}

/// **What one terminal is drawn into**: the texture, and the stencil holding the round corners it
/// is cut to — `None` when nothing round holds it.
pub(crate) struct TerminalTarget<'a> {
    pub(crate) view: &'a wgpu::TextureView,
    pub(crate) stencil: Option<&'a wgpu::TextureView>,
}

/// **Draw the terminal surface `surface` a scene asked for**, if it is one of `terminals`. A
/// surface nobody can draw is left out rather than guessed at.
pub(crate) fn draw_surface(
    state: &mut AppState,
    terminals: &[TerminalRenderState],
    surface: &heca_grid_ui::SurfaceAt,
    target: &TerminalTarget<'_>,
    encoder: &mut wgpu::CommandEncoder,
) {
    if let Some(terminal) = terminals.iter().find(|t| t.id.0 == surface.id) {
        draw_terminal(state, terminal, surface, target, encoder);
    }
}

/// **Draw one terminal where the scene put it**, cut by the clip in force there: its retained
/// texture, then its cursor and selection over it — or, for a terminal with no retained layer yet,
/// the full render.
///
/// A picture of it (an echo, such as the one carried under the pointer) is its texture alone, in
/// the picture's box and at the picture's opacity: the cursor and the selection belong to where
/// the terminal is. A terminal with nothing to draw (no room or no snapshot yet) is skipped.
fn draw_terminal(
    state: &mut AppState,
    terminal: &TerminalRenderState,
    at: &heca_grid_ui::SurfaceAt,
    target: &TerminalTarget<'_>,
    encoder: &mut wgpu::CommandEncoder,
) {
    let (Some(room), Some(mount)) = (terminal.content_rect, terminal.mount.as_ref()) else {
        return;
    };
    let surface_physical_size = state.window.inner_size();
    // **Nothing of it on screen, nothing drawn** — not its texture, and not its caret.
    let Some(Shown {
        rect,
        content_clip,
        scissor,
    }) = shown(at, room, state.scale_factor, surface_physical_size)
    else {
        return;
    };
    let blitted = blit_retained_terminal_layer(
        state,
        terminal.id,
        encoder,
        target,
        (
            surface_physical_size.width as f32,
            surface_physical_size.height as f32,
        ),
        at.rect,
        at,
    );
    if at.echo {
        return;
    }
    let selection_overlay = selection_overlay_for_terminal(state, terminal.id, &mount.snapshot);
    if blitted {
        queue_terminal_dynamic_overlays(
            &mut state.text_renderer,
            &mut state.primitive_renderer,
            mount,
            rect,
            selection_overlay,
            matches!(state.input_mode, InputMode::Selection),
        );
        state.primitive_renderer.render_clipped(
            &state.device,
            target.view,
            encoder,
            Some(scissor),
            target.stencil,
        );
    } else {
        let font_size = state.terminal_font_size(terminal.id);
        render_terminal_mount(
            TerminalRenderPassContext {
                text_renderer: &mut state.text_renderer,
                primitive_renderer: &mut state.primitive_renderer,
                device: &state.device,
                queue: &state.queue,
                view: target.view,
                encoder,
                scale_factor: state.scale_factor,
                surface_physical_size,
                content_clip,
                stencil: target.stencil,
            },
            TerminalStyle {
                font_size,
                families: terminal_font_families_from(&state.font_config.family),
                surface_alpha: terminal.opacity,
                ligatures: state.appearance.terminal.ligatures,
                hyperlink_style: hyperlink_decor_from(state.appearance.terminal.hyperlink_style),
                hyperlink_color: state
                    .appearance
                    .terminal
                    .hyperlink_color
                    .unwrap_or(state.theme.accent)
                    .to_f32x4(),
            },
            TerminalMount {
                content_rect: rect,
                surface_rect: at.rect,
                ..mount.clone()
            },
            selection_overlay,
        );
    }
}

/// **What of a terminal shows**: where its grid is drawn, the clip in force there, and the part of
/// the window that clip leaves, in physical px.
#[derive(Debug, PartialEq)]
struct Shown {
    rect: Rectangle,
    content_clip: Rectangle,
    scissor: (u32, u32, u32, u32),
}

/// **What of the terminal the scene put at `at` is on screen** — `None` when none of it is: a
/// clip with no room left, or one past the window's edge. Its grid's size is what the layout gave
/// it (minus its padding, `room`); its place is where the scene drew it, held in by that padding.
fn shown(
    at: &heca_grid_ui::SurfaceAt,
    room: Rectangle,
    scale_factor: f64,
    window: winit::dpi::PhysicalSize<u32>,
) -> Option<Shown> {
    let rect = Rectangle::new(
        heca_core::layout::Point::new(at.rect.loc.x + room.loc.x, at.rect.loc.y + room.loc.y),
        room.size,
    );
    let content_clip = at.clip.unwrap_or(rect);
    let scissor = pane_scissor_rect(
        content_clip.loc.x as f32,
        content_clip.loc.y as f32,
        content_clip.size.w as f32,
        content_clip.size.h as f32,
        scale_factor,
        window,
    )?;
    Some(Shown {
        rect,
        content_clip,
        scissor,
    })
}

pub(crate) struct TerminalRenderPassContext<'a> {
    pub(crate) text_renderer: &'a mut TextRenderer,
    pub(crate) primitive_renderer: &'a mut PrimitiveRenderer,
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) view: &'a wgpu::TextureView,
    pub(crate) encoder: &'a mut wgpu::CommandEncoder,
    pub(crate) scale_factor: f64,
    pub(crate) surface_physical_size: winit::dpi::PhysicalSize<u32>,
    pub(crate) content_clip: Rectangle,
    /// Rounded content-clip mask. When `Some`, terminal surface/cells/selection/cursor
    /// + glyphs test against it so content follows the pane's rounded border.
    pub(crate) stencil: Option<&'a wgpu::TextureView>,
}

pub(crate) fn render_terminal_mount(
    render_ctx: TerminalRenderPassContext<'_>,
    terminal_style: TerminalStyle<'_>,
    mount: TerminalMount,
    selection_overlay: Option<SelectionOverlay>,
) {
    let TerminalRenderPassContext {
        text_renderer,
        primitive_renderer,
        device,
        queue,
        view,
        encoder,
        scale_factor,
        surface_physical_size,
        content_clip,
        stencil,
    } = render_ctx;
    let TerminalMount {
        content_rect,
        surface_rect,
        snapshot,
        damage: _damage,
    } = mount;
    let content_box = rect_to_text_box(content_rect);
    let surface_box = rect_to_text_box(surface_rect);
    // Glyphs are held in by the content box (the padding ring stays clear of
    // text), so the *text* clip stays content-scoped.
    let clip_x = content_box.x.max(content_clip.loc.x as f32);
    let clip_y = content_box.y.max(content_clip.loc.y as f32);
    let clip_right =
        (content_box.x + content_box.w).min((content_clip.loc.x + content_clip.size.w) as f32);
    let clip_bottom =
        (content_box.y + content_box.h).min((content_clip.loc.y + content_clip.size.h) as f32);
    let clip_w = (clip_right - clip_x).max(0.0);
    let clip_h = (clip_bottom - clip_y).max(0.0);
    // The *primitive* pass must scissor to the surface box instead: the base
    // background spans the whole surface (the padding is inside it), so a
    // content-scoped scissor here would crop exactly that ring away in this
    // direct pass — the same artifact the row-band path used to show.
    let scissor_x = surface_box.x.max(content_clip.loc.x as f32);
    let scissor_y = surface_box.y.max(content_clip.loc.y as f32);
    let scissor_right =
        (surface_box.x + surface_box.w).min((content_clip.loc.x + content_clip.size.w) as f32);
    let scissor_bottom =
        (surface_box.y + surface_box.h).min((content_clip.loc.y + content_clip.size.h) as f32);
    // Nothing of it on screen: nothing queued, nothing drawn (`None` is not "unclipped" — see
    // `pane_scissor_rect`).
    let Some(clip_rect) = pane_scissor_rect(
        scissor_x,
        scissor_y,
        (scissor_right - scissor_x).max(0.0),
        (scissor_bottom - scissor_y).max(0.0),
        scale_factor,
        surface_physical_size,
    ) else {
        return;
    };
    let clip_rect = Some(clip_rect);
    {
        text_renderer.set_clip(Some([clip_x, clip_y, clip_w, clip_h]));
        let mut terminal_renderer = TerminalRenderer::new(text_renderer, primitive_renderer);
        terminal_renderer.render_snapshot(
            &snapshot,
            content_box,
            terminal_style,
            Some(surface_box),
        );
        if let Some(ref overlay) = selection_overlay {
            terminal_renderer.render_selection_overlay(
                overlay,
                content_box,
                snapshot.cell_w,
                snapshot.cell_h,
            );
        }
        text_renderer.set_clip(None);
    }

    primitive_renderer.render_clipped(device, view, encoder, clip_rect, stencil);
    text_renderer.render(queue, view, encoder, stencil);
    {
        let mut terminal_renderer = TerminalRenderer::new(text_renderer, primitive_renderer);
        terminal_renderer.render_cursor_overlay(&snapshot, content_box);
    }
    primitive_renderer.render_clipped(device, view, encoder, clip_rect, stencil);
}

#[cfg(test)]
mod tests {
    use super::{Shown, shown};
    use heca_core::layout::{Point, Rectangle, Size};

    const WINDOW: winit::dpi::PhysicalSize<u32> = winit::dpi::PhysicalSize::new(800, 600);

    fn at(rect: Rectangle, clip: Option<Rectangle>) -> heca_grid_ui::SurfaceAt {
        heca_grid_ui::SurfaceAt {
            id: 1,
            rect,
            alpha: 1.0,
            clip,
            echo: false,
            rounded: None,
        }
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(w, h))
    }

    /// **A terminal its clip hides entirely shows nothing** — so neither its texture nor its caret
    /// is drawn. A clip with no room left (a column scrolled out of its workspace, under the
    /// sidebar) gave no scissor, which the renderer took as "no clip", and the caret was drawn
    /// over the sidebar.
    #[test]
    fn a_terminal_its_clip_hides_shows_nothing() {
        let room = rect(4.0, 4.0, 300.0, 200.0);
        assert_eq!(
            shown(&at(rect(900.0, 0.0, 308.0, 208.0), None), room, 1.0, WINDOW),
            None
        );
        assert_eq!(
            shown(
                &at(
                    rect(100.0, 0.0, 308.0, 208.0),
                    Some(rect(100.0, 0.0, 0.0, 208.0))
                ),
                room,
                1.0,
                WINDOW,
            ),
            None,
        );
    }

    /// A terminal on screen is drawn inside its padding and cut to its clip.
    #[test]
    fn a_terminal_on_screen_is_cut_to_its_clip() {
        let room = rect(4.0, 4.0, 300.0, 200.0);
        let clip = rect(100.0, 0.0, 150.0, 208.0);
        assert_eq!(
            shown(
                &at(rect(100.0, 0.0, 308.0, 208.0), Some(clip)),
                room,
                1.0,
                WINDOW
            ),
            Some(Shown {
                rect: rect(104.0, 4.0, 300.0, 200.0),
                content_clip: clip,
                scissor: (100, 0, 150, 208),
            }),
        );
    }
}
