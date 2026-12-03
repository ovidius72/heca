//! **One frame, in the order it is drawn.** `render_frame` (in `render.rs`) is the list of phases;
//! each phase lives here as a function or a method of [`Frame`], named for what it does:
//!
//! 1. [`begin`] — what has to be true before anything is drawn, and the values every phase reads;
//! 2. [`paint_window`] — the window (workspace, chrome and surfaces) laid out and painted into one
//!    scene, so every terminal has its room; [`collect_panes`] and [`sync_terminal_layers`] bring
//!    the terminals up to date;
//! 3. [`Frame::open`] — the surface, the command encoder and the views the frame draws into;
//! 4. [`Frame::clear_and_background`], [`Frame::flush_window`], [`Frame::finish`] — the passes.

use crate::app::scene_flush::{ChromePassOpts, Flushed, flush_scene};
use crate::app::terminal_render::TerminalRenderState;
use crate::app_state::AppState;

mod damage;
mod draw;
mod host_work;
mod panes;

pub(crate) use damage::Repaint;

use host_work::{HostTargets, do_host_work};
pub(crate) use panes::OnScreen;
pub(super) use panes::{collect_panes, paint_window, sync_terminal_layers};

/// What every phase of a frame reads, worked out once at the top.
pub(super) struct FrameValues {
    /// The window in physical pixels.
    phys_size: winit::dpi::PhysicalSize<u32>,
    scale: f32,
    /// The window in logical pixels.
    w: f32,
    h: f32,
    glow_alpha_scale: f32,
    surface_alpha: f32,
    /// Floating panes use independent opacity/blur/border knobs so they can stay readable (opaque
    /// by default) while tiled panes are frosted.
    floating_surface_alpha: f32,
}

/// **Every terminal a frame draws.** Each is drawn where the scene puts it and cut by what cuts it
/// there, so what holds it — a column, a float, a dock, an overlay, a picture under the pointer —
/// is not told apart here.
pub(in crate::app) struct FrameTerminals(pub(in crate::app) Vec<TerminalRenderState>);

impl FrameTerminals {
    pub(in crate::app) fn all(&self) -> impl Iterator<Item = &TerminalRenderState> {
        self.0.iter()
    }
}

/// Everything the frame draws into.
pub(super) struct Frame {
    v: FrameValues,
    surface_texture: wgpu::SurfaceTexture,
    view: wgpu::TextureView,
    encoder: wgpu::CommandEncoder,
    /// The persistent scene texture the passes draw into. A handle, not a borrow of the compositor,
    /// so a phase can hand `&mut state` to the flush while it holds the view.
    scene: wgpu::TextureView,
    /// Stencil buffer paired with the scene texture: holds the round corners a terminal is cut to,
    /// written just before it is drawn.
    stencil: wgpu::TextureView,
    /// What the flushes leave for the end: overlay content (hover tooltips, popovers) from every
    /// surface — panes, floats, chrome — flushed once at the very end, above all bases (the
    /// surface-compositor top band), and where each terminal was drawn.
    flushed: Flushed,
    /// The part of the scene this frame repaints (logical px), `None` for all of it.
    damage: Option<heca_grid_ui::Rectangle>,
}

/// **Before anything is drawn**: mount what widgets asked to open, bring the retained trees up to
/// date, read the values the phases share, and reset the renderers' per-frame buffers. `None` when
/// nothing asked for a frame.
pub(super) fn begin(state: &mut AppState) -> Option<FrameValues> {
    if !state.client.projection_ready() {
        return None;
    }
    // Mount whatever a widget asked to open since the last frame: a declared context menu is a
    // layer, and this is the one moment the host has `&mut AppState` and has not yet drawn.
    crate::chrome::drain_pending_menus(state);
    // And the drags that finished: the same shape, drained in the same breath.
    crate::chrome::drain_pending_drops(state);
    if !state.needs_redraw {
        return None;
    }
    state.needs_redraw = false;
    let _ = crate::chrome::sync_chrome_state(state);
    // The window's frame first: the bars take their rows and the panes cell what is left, and the
    // tiling engine is told the cell's size — so the workspace below is placed in the box it is
    // drawn in, on this very frame.
    panes::lay_out_frame(state);
    // Tell the workspace what the columns and the floats are this frame: it keeps the panes that
    // are still there, builds the ones that arrived and places each itself.
    crate::app::places::sync(state);
    crate::chrome::seat_workspace(state);
    crate::app::tree_focus::give_focused_pane_the_keyboard(state);
    // A terminal is kept only while something owns it: a pane that is shown, or a named terminal.
    crate::chrome::panes::terminal::retain_owned(state);
    // The terminals extensions declared since the last frame are started now, so the scenes
    // painted next already place them.
    crate::chrome::panes::terminal::start_declared(state);
    crate::chrome::panes::terminal::sync_titles(state);

    let phys_size = state.window.inner_size();
    let scale = state.scale_factor as f32;
    state.text_renderer.begin_frame();
    state.text_renderer.set_clip(None);
    // Reset the grid renderer's persistent vertex/index buffer offsets once per frame so each flush
    // appends at a distinct region (see `scene_flush::flush_base`).
    state.grid_renderer.begin_frame();

    // The three pane frame colours are **not** read here. A pane's frame colour is its own —
    // written onto the pane by the workspace, which is also where it becomes the hue the pane
    // publishes to its contents. Reading them here meant the host decided how a widget looked.
    Some(FrameValues {
        phys_size,
        scale,
        w: phys_size.width as f32 / scale,
        h: phys_size.height as f32 / scale,
        glow_alpha_scale: heca_renderer::scene::glow_alpha_scale_for_background(
            state.theme.background.to_f32x4(),
        ),
        surface_alpha: state.terminal_surface_opacity(),
        floating_surface_alpha: state.terminal_floating_surface_opacity(),
    })
}

impl Frame {
    /// **Open the frame's surface and command encoder.** `None` when the surface is not there to
    /// draw into (lost, outdated): the frame is skipped.
    pub(super) fn open(state: &mut AppState, v: FrameValues) -> Option<Self> {
        let surface_texture = match state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Lost => {
                state
                    .surface
                    .configure(&state.device, &state.surface_config);
                return None;
            }
            // Outdated, occluded, timed out or invalid: skip this frame.
            _ => return None,
        };
        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("render"),
            });
        Some(Self {
            v,
            surface_texture,
            view,
            encoder,
            scene: state.compositor.scene_view().clone(),
            stencil: state.compositor.stencil_view().clone(),
            flushed: Flushed::default(),
            damage: None,
        })
    }

    /// What one flush needs. The part of the scene it repaints is the frame's damage, which every
    /// renderer reads for itself ([`heca_renderer::set_frame_damage`]).
    fn pass(&self) -> ChromePassOpts {
        ChromePassOpts {
            glow_alpha_scale: self.v.glow_alpha_scale,
        }
    }

    /// **Limit every pass into the scene to `damage`** (logical px; `None` repaints it all) —
    /// until [`finish`](Self::finish) lifts it.
    pub(super) fn limit_to(&mut self, damage: Option<heca_grid_ui::Rectangle>) {
        self.damage = damage;
        let rect = damage.map(|r| {
            [
                r.loc.x as f32,
                r.loc.y as f32,
                r.size.w as f32,
                r.size.h as f32,
            ]
        });
        heca_renderer::set_frame_damage(
            rect,
            self.v.scale,
            [self.v.phys_size.width, self.v.phys_size.height],
        );
    }

    /// **The top band, then present**: every surface's overlay content (tooltips, popovers), above
    /// all bases, flushed segment by segment like any scene — so a terminal inside an overlay is
    /// drawn where its segment puts it — and the scene texture onto the screen.
    pub(super) fn finish(mut self, state: &mut AppState, terminals: &FrameTerminals) {
        let pass = self.pass();
        let targets = HostTargets::new(&self.scene, &self.stencil, &self.v);
        let overlays = std::mem::take(&mut self.flushed.overlays);
        for segment in &overlays {
            flush_scene(
                state,
                segment,
                &pass,
                &self.scene,
                &mut self.encoder,
                &mut self.flushed,
                &mut |state, work, encoder| do_host_work(state, terminals, &targets, work, encoder),
            );
        }
        std::mem::take(&mut self.flushed.drawn).settle(state);
        // The scene is complete: what is drawn next (a terminal's layer, the next frame's
        // preparation) is not limited to this frame's damage.
        heca_renderer::set_frame_damage(
            None,
            1.0,
            [self.v.phys_size.width, self.v.phys_size.height],
        );
        state.compositor.blit(&self.view, &mut self.encoder);
        state.queue.submit(std::iter::once(self.encoder.finish()));
        state.queue.present(self.surface_texture);
        state.client.frame_presented();
    }
}
