//! Keeping every terminal's retained texture up to date.

use super::damage::{
    TerminalCopyBand, graphics_signature, image_row_ranges, retained_damage_to_apply, rows_to_draw,
    terminal_damage_copy_bands,
};
use crate::app::terminal_host::TerminalMount;
use crate::app::terminal_render::{TerminalRenderState, rect_to_text_box};
use crate::app_state::AppState;
use crate::chrome::panes::terminal::TerminalId;
use heca_core::backend::TerminalDamage;
use heca_core::layout::{Point, Rectangle, Size};
use heca_renderer::image::ImageLayer;
use heca_renderer::terminal::{TerminalRenderer, TerminalStyle};
use std::hash::{Hash, Hasher};

pub(crate) fn sync_retained_terminal_layers(
    state: &mut AppState,
    panes: &[TerminalRenderState],
    terminal_style: TerminalStyle<'_>,
    window_logical_size: (f32, f32),
    window_physical_size: winit::dpi::PhysicalSize<u32>,
) {
    retain_live_terminal_layers(state);

    // One image-cache generation per frame; upload marks images used, then stale
    // textures (scrolled-off / closed panes) are evicted after the pane loop.
    state.image_renderer.begin_frame();
    // Whether any visible pane shows an animated image, so the redraw loop keeps
    // ticking frames (`terminal-task-24`).
    let mut any_animated = false;

    for pane in panes {
        let Some(mount) = pane.mount.as_ref() else {
            state.terminal_layers.remove(&pane.id);
            continue;
        };

        // A terminal's own font zoom and opacity: start from the shared style and override them
        // for this terminal. The render key already folds in `font_size`, so a zoom change on one
        // terminal repaints only its retained layer.
        let mut pane_style = terminal_style;
        pane_style.font_size = state.terminal_font_size(pane.id);
        pane_style.surface_alpha = pane.opacity;
        let render_key = terminal_layer_render_key(&pane_style, mount.surface_rect.size);

        let physical_size = retained_terminal_texture_size(mount.surface_rect, state.scale_factor);
        // The offscreen scratch must match the pane's exact physical size. A
        // larger reused target would render the terminal at the wrong pixel
        // density and then crop the top-left subset during the copy into the
        // retained layer, which showed up as oversized glyphs while resizing and
        // hidden freshly typed content when damaged frames were presented live.
        state.terminal_layer_scratch.ensure_size(
            &state.device,
            state.surface_config.format,
            physical_size.width,
            physical_size.height,
        );

        let layer = state.terminal_layers.entry(pane.id).or_insert_with(|| {
            crate::app_state::RetainedTerminalLayer::new(
                &state.device,
                state.surface_config.format,
                physical_size.width,
                physical_size.height,
                render_key,
            )
        });

        let resized = layer.ensure_size(
            &state.device,
            state.surface_config.format,
            physical_size.width,
            physical_size.height,
        );
        let render_key_changed = layer.render_key != render_key;
        if render_key_changed {
            layer.render_key = render_key;
        }
        // A layer created this frame is transparent, so its first update paints
        // the whole texture even though `ensure_size` reports no resize (it was
        // created at the current size). Consumed either way — from here on the
        // layer has a last frame to retain.
        let created = layer.first_update;
        layer.first_update = false;

        let graphics_sig = graphics_signature(&mount.snapshot.graphics);
        let graphics_changed = layer.graphics_sig != graphics_sig;
        let image_rows_now = image_row_ranges(&mount.snapshot.graphics, mount.snapshot.rows);

        // Upload new images and advance any animated ones (`terminal-task-24`).
        // Done before the damage decision so a frame advance — which changes pixels
        // without changing the placement signature — can damage the image's rows.
        let anim_advanced =
            state
                .image_renderer
                .upload_images(&state.device, &state.queue, &mount.snapshot.images);
        any_animated |= mount.snapshot.images.iter().any(|img| img.is_animated());

        // The retained layer holds the last frame's content. The decision below
        // is the whole point of the retained-content foundation (`terminal-00b`):
        // when there is nothing to do we skip the update entirely so unchanged
        // rows stay visible; otherwise only the dirty rows — text damage plus the
        // rows the inline images cover (`terminal-task-23`) — are re-rendered. A
        // resize, projection or style change still forces a full repaint. An image placement
        // change or animation frame advance damages the image rows (old ∪ new).
        let Some(damage) = retained_damage_to_apply(
            resized || created,
            render_key_changed,
            graphics_changed || anim_advanced,
            &mount.damage,
            &image_rows_now,
            &layer.image_rows,
        ) else {
            continue;
        };
        layer.graphics_sig = graphics_sig;
        layer.image_rows = image_rows_now;

        render_terminal_layer_update(
            state,
            pane.id,
            mount,
            &damage,
            pane_style,
            window_logical_size,
            window_physical_size,
        );
    }

    state.has_animated_images = any_animated;

    // Drop image textures not referenced for a while (panes scrolled past the
    // image or closed). Generous grace so re-scrolling to a recent image does not
    // re-upload it; the retained layer keeps showing on-screen images regardless.
    state
        .image_renderer
        .evict_unused(IMAGE_TEXTURE_MAX_AGE_FRAMES);
}

/// Frames an unreferenced inline-image texture survives before eviction (~10s at
/// 60fps). The retained layer still shows any on-screen image; this only bounds
/// GPU memory for images no longer being re-rendered.
const IMAGE_TEXTURE_MAX_AGE_FRAMES: u64 = 600;

fn retain_live_terminal_layers(state: &mut AppState) {
    let backends = &state.client.backends;
    state
        .terminal_layers
        .retain(|id, _| backends.is_issued(*id));
    // A terminal's own font zoom ends with it, so the map does not keep ended terminals.
    state.terminal_zoom.retain(|id| backends.is_issued(id));
}

fn terminal_layer_render_key(style: &TerminalStyle<'_>, size: Size) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    // The shader sees the logical dimensions as f32. Distinct projections can
    // share one rounded physical texture, even when the PTY grid is unchanged.
    (size.w as f32).to_bits().hash(&mut hasher);
    (size.h as f32).to_bits().hash(&mut hasher);
    style.font_size.to_bits().hash(&mut hasher);
    style.surface_alpha.to_bits().hash(&mut hasher);
    style.families.normal.hash(&mut hasher);
    style.families.bold.hash(&mut hasher);
    style.families.italic.hash(&mut hasher);
    style.families.bold_italic.hash(&mut hasher);
    style.ligatures.hash(&mut hasher);
    hasher.finish()
}

fn retained_terminal_texture_size(
    surface_rect: Rectangle,
    scale_factor: f64,
) -> winit::dpi::PhysicalSize<u32> {
    let scale = scale_factor as f32;
    let width = (surface_rect.size.w as f32 * scale).ceil().max(1.0) as u32;
    let height = (surface_rect.size.h as f32 * scale).ceil().max(1.0) as u32;
    winit::dpi::PhysicalSize::new(width, height)
}

fn render_terminal_layer_update(
    state: &mut AppState,
    terminal: TerminalId,
    mount: &TerminalMount,
    damage: &TerminalDamage,
    terminal_style: TerminalStyle<'_>,
    window_logical_size: (f32, f32),
    window_physical_size: winit::dpi::PhysicalSize<u32>,
) {
    let logical_size = (
        mount.surface_rect.size.w as f32,
        mount.surface_rect.size.h as f32,
    );
    let physical_size = retained_terminal_texture_size(mount.surface_rect, state.scale_factor);

    state
        .primitive_renderer
        .set_screen_size(&state.queue, logical_size.0, logical_size.1);
    state
        .text_renderer
        .set_screen_size(&state.queue, logical_size.0, logical_size.1);
    state
        .text_renderer
        .set_target_size(physical_size.width, physical_size.height);
    state.text_renderer.set_clip(None);
    // A terminal's layer is its own texture, not the window's scene: nothing of it is limited to
    // the window's damage.
    heca_renderer::set_frame_damage(None, 1.0, [physical_size.width, physical_size.height]);

    // Inline images draw in the same logical space as the primitive/text passes.
    // Textures were already uploaded/advanced in `sync_retained_terminal_layers`
    // before the damage decision; here we just queue one quad per placement to
    // flush into the scratch around the glyph pass below. The grid sits at the
    // content inset (the padding), not the texture's corner.
    state
        .image_renderer
        .set_screen_size(&state.queue, logical_size.0, logical_size.1);
    let grid_origin = (
        mount.content_rect.loc.x as f32,
        mount.content_rect.loc.y as f32,
    );
    for placement in &mount.snapshot.graphics {
        state.image_renderer.queue_placement(
            placement,
            grid_origin.0,
            grid_origin.1,
            mount.snapshot.cell_w,
            mount.snapshot.cell_h,
        );
    }

    let mut encoder = state
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("terminal_layer_update"),
        });
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some("terminal_layer_clear_scratch"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: state.terminal_layer_scratch.view(),
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        timestamp_writes: None,
    });

    let copy_bands = queue_terminal_bands(
        &mut TerminalRenderer::new(&mut state.text_renderer, &mut state.primitive_renderer),
        mount,
        damage,
        terminal_style,
        state.scale_factor,
        physical_size.height,
    );
    state.primitive_renderer.render(
        &state.device,
        state.terminal_layer_scratch.view(),
        &mut encoder,
    );
    // Under-text images (z < 0) sit above cell backgrounds but below the glyphs.
    state.image_renderer.render(
        &state.device,
        state.terminal_layer_scratch.view(),
        &mut encoder,
        ImageLayer::UnderText,
    );
    state.text_renderer.render(
        &state.queue,
        state.terminal_layer_scratch.view(),
        &mut encoder,
        None,
    );
    // Over-text images (z >= 0, the default) sit above the glyphs.
    state.image_renderer.render(
        &state.device,
        state.terminal_layer_scratch.view(),
        &mut encoder,
        ImageLayer::OverText,
    );

    let layer_texture = state
        .terminal_layers
        .get(&terminal)
        .expect("terminal layer must exist before updating")
        .texture();
    copy_terminal_bands(
        &mut encoder,
        state.terminal_layer_scratch.texture(),
        layer_texture,
        &copy_bands,
    );

    state.queue.submit(std::iter::once(encoder.finish()));
    state.primitive_renderer.set_screen_size(
        &state.queue,
        window_logical_size.0,
        window_logical_size.1,
    );
    state
        .text_renderer
        .set_screen_size(&state.queue, window_logical_size.0, window_logical_size.1);
    state
        .text_renderer
        .set_target_size(window_physical_size.width, window_physical_size.height);
}

/// Replace each dirty band at the same physical offset in the retained layer.
fn copy_terminal_bands(
    encoder: &mut wgpu::CommandEncoder,
    scratch: &wgpu::Texture,
    layer: &wgpu::Texture,
    bands: &[TerminalCopyBand],
) {
    for band in bands {
        let origin = wgpu::Origin3d {
            y: band.y,
            ..Default::default()
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                origin,
                ..scratch.as_image_copy()
            },
            wgpu::TexelCopyTextureInfo {
                origin,
                ..layer.as_image_copy()
            },
            wgpu::Extent3d {
                height: band.height,
                ..layer.size()
            },
        );
    }
}

/// Draw neighbouring rows into scratch, but replace only the original damage in the layer.
fn queue_terminal_bands(
    renderer: &mut TerminalRenderer<'_>,
    mount: &TerminalMount,
    damage: &TerminalDamage,
    style: TerminalStyle<'_>,
    scale_factor: f64,
    texture_height: u32,
) -> Vec<TerminalCopyBand> {
    let surface = Rectangle::new(Point::new(0.0, 0.0), mount.surface_rect.size);
    renderer.render_snapshot_damage(
        &mount.snapshot,
        rect_to_text_box(mount.content_rect),
        style,
        Some(rect_to_text_box(surface)),
        &rows_to_draw(damage, mount.snapshot.rows),
    );
    terminal_damage_copy_bands(
        damage,
        &mount.snapshot,
        surface.size.h as f32,
        mount.content_rect.loc.y as f32,
        scale_factor,
        texture_height,
    )
}

#[cfg(test)]
mod regression;

#[cfg(test)]
mod tests;
