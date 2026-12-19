//! Putting a retained terminal texture on screen, and the cursor and selection over it.

use crate::app::terminal_host::TerminalMount;
use crate::app::terminal_render::{TerminalTarget, rect_to_text_box};
use crate::app_state::AppState;
use crate::chrome::panes::terminal::TerminalId;
use heca_core::layout::Rectangle;
use heca_renderer::primitive::PrimitiveRenderer;
use heca_renderer::terminal::{SelectionOverlay, TerminalRenderer};
use heca_renderer::text::TextRenderer;

/// **Put `terminal`'s retained texture where its surface goes** (`rect` — the scene's
/// whole box for the terminal; the texture covers the padding too, so the background
/// reaches every side the grid is held in from): stretched to that box, cropped to the
/// clip in force there, at the scene's opacity. `false` when it has no texture yet.
pub(crate) fn blit_retained_terminal_layer(
    state: &AppState,
    terminal: TerminalId,
    encoder: &mut wgpu::CommandEncoder,
    target: &TerminalTarget<'_>,
    viewport_px: (f32, f32),
    rect: heca_grid_ui::Rectangle,
    at: &heca_grid_ui::SurfaceAt,
) -> bool {
    let Some(layer) = state.terminal_layers.get(&terminal) else {
        return false;
    };
    TerminalBlit {
        device: &state.device,
        queue: &state.queue,
        backdrop: &state.backdrop,
        target,
        viewport_px,
        scale: state.scale_factor as f32,
    }
    .draw(encoder, layer.view(), rect, at.clip, at.alpha);
    true
}

/// The scene resources for placing a retained layer, independent of the window.
pub(super) struct TerminalBlit<'a> {
    pub(super) device: &'a wgpu::Device,
    pub(super) queue: &'a wgpu::Queue,
    pub(super) backdrop: &'a heca_renderer::backdrop::Backdrop,
    pub(super) target: &'a TerminalTarget<'a>,
    pub(super) viewport_px: (f32, f32),
    pub(super) scale: f32,
}

impl TerminalBlit<'_> {
    pub(super) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        rect: heca_grid_ui::Rectangle,
        clip: Option<heca_grid_ui::Rectangle>,
        alpha: f32,
    ) {
        // The part of the terminal that shows: all of it, or what its clip leaves. The texture is
        // cropped to match, so what shows is the same picture, not a squeezed one.
        let shown = match clip {
            Some(clip) => rect.intersection(clip),
            None => Some(rect),
        };
        let Some(shown) = shown else {
            return;
        };
        let uv = [
            ((shown.loc.x - rect.loc.x) / rect.size.w) as f32,
            ((shown.loc.y - rect.loc.y) / rect.size.h) as f32,
            ((shown.loc.x + shown.size.w - rect.loc.x) / rect.size.w) as f32,
            ((shown.loc.y + shown.size.h - rect.loc.y) / rect.size.h) as f32,
        ];
        let scale = self.scale;
        self.backdrop.draw(
            self.device,
            self.queue,
            encoder,
            self.target.view,
            source,
            self.viewport_px,
            (
                shown.loc.x as f32 * scale,
                shown.loc.y as f32 * scale,
                shown.size.w as f32 * scale,
                shown.size.h as f32 * scale,
            ),
            Some(uv),
            alpha,
            0.0,
            self.target.stencil,
        );
    }
}

pub(crate) fn queue_terminal_dynamic_overlays(
    text_renderer: &mut TextRenderer,
    primitive_renderer: &mut PrimitiveRenderer,
    mount: &TerminalMount,
    rect: Rectangle,
    selection_overlay: Option<SelectionOverlay>,
    hide_cursor: bool,
) {
    let content_box = rect_to_text_box(rect);
    let mut terminal_renderer = TerminalRenderer::new(text_renderer, primitive_renderer);
    if let Some(ref overlay) = selection_overlay {
        terminal_renderer.render_selection_overlay(
            overlay,
            content_box,
            mount.snapshot.cell_w,
            mount.snapshot.cell_h,
        );
    }
    // Hide the host terminal cursor when Selection mode is active so the
    // selection caret (rendered by the SelectionOverlay) is the only cursor visible.
    if !hide_cursor {
        terminal_renderer.render_cursor_overlay(&mount.snapshot, content_box);
    }
}
