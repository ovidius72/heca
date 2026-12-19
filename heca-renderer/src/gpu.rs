//! **The GPU a window draws with** — surface, device, queue and swap-chain configuration, set up
//! from a window the one way every surface needs it (the app and the showcase). One setup for every
//! window that draws: two copies of a setup drift, and every wgpu upgrade would have to find both.

use std::sync::Arc;

use winit::window::Window;

/// What drawing into one window takes, once the GPU is set up for it.
pub struct WindowGpu {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The swap-chain configuration, already applied to `surface`. A resize changes its size and
    /// calls `surface.configure` again.
    pub config: wgpu::SurfaceConfiguration,
}

impl WindowGpu {
    /// Set up the GPU for `window`: any backend, the default adapter, an sRGB swap chain sized to the
    /// window, vsync. `label` names the device in GPU debuggers. `transparent` asks for a
    /// compositing mode that lets the desktop show through the window.
    pub async fn new(window: Arc<Window>, label: &str, transparent: bool) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let size = window.inner_size();
        let surface = instance
            .create_surface(window)
            .expect("Failed to create surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .expect("Failed to find an appropriate adapter");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some(label),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .expect("Failed to create device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            // **Two frames queued to the screen.** One was tried: a frame asked right after another
            // then waited for the screen to show the first, and typing in a program that redraws on
            // every key (Claude Code) measured 27 ms from key to character instead of 16.
            desired_maximum_frame_latency: 2,
            alpha_mode: alpha_mode(&caps.alpha_modes, transparent),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        Self {
            surface,
            device,
            queue,
            config,
        }
    }

    /// The colour format every renderer draws in: the swap chain's.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }
}

/// The compositing alpha mode for a window. A transparent window wants the desktop to show through,
/// so it prefers premultiplied — matching the renderers' premultiplied blending — then
/// postmultiplied; an opaque one prefers `Opaque`. Either way it falls back to the first mode the
/// surface offers.
fn alpha_mode(modes: &[wgpu::CompositeAlphaMode], transparent: bool) -> wgpu::CompositeAlphaMode {
    use wgpu::CompositeAlphaMode::*;
    let preferred: &[wgpu::CompositeAlphaMode] = if transparent {
        &[PreMultiplied, PostMultiplied]
    } else {
        &[Opaque]
    };
    preferred
        .iter()
        .find(|mode| modes.contains(mode))
        .or(modes.first())
        .copied()
        .unwrap_or(Auto)
}

/// One immutable index buffer for all pages of a quad stream. Bound
/// each page by the device limit and by the renderer's upload budget.
pub(crate) fn quad_page<V>(device: &wgpu::Device, bytes: u64) -> (usize, wgpu::Buffer) {
    use wgpu::util::DeviceExt;
    let capacity =
        (bytes.min(device.limits().max_buffer_size) / size_of::<[V; 4]>() as u64) as usize;
    assert!(capacity > 0);
    let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("quad indices"),
        contents: bytemuck::cast_slice(&quad_indices(capacity)),
        usage: wgpu::BufferUsages::INDEX,
    });
    (capacity, indices)
}

/// Index list (`0,1,2, 0,2,3` per quad) for `quad_count` quads.
pub(crate) fn quad_indices(quad_count: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(quad_count * 6);
    for q in 0..quad_count as u32 {
        let base = q * 4;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    indices
}

/// A device with no window, for tests that render into an offscreen texture. `None` when the
/// machine has no GPU adapter (a CI runner): the reason is printed.
#[cfg(any(test, feature = "testing"))]
pub fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    headless_with_limits(wgpu::Limits::default())
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn headless_with_limits(
    required_limits: wgpu::Limits,
) -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
        Ok(adapter) => adapter,
        Err(error) => {
            eprintln!("SKIPPED: no GPU adapter on this machine ({error})");
            return None;
        }
    };
    Some(
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits,
            ..Default::default()
        }))
        .expect("a rendering device"),
    )
}

/// Read a single RGBA8 test texture in row order, stripping GPU row padding.
#[cfg(any(test, feature = "testing"))]
pub fn rgba8_pixels(device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::Texture) -> Vec<u8> {
    rgba8_mip_pixels(device, queue, target, 0)
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn rgba8_mip_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
    level: u32,
) -> Vec<u8> {
    let size = target.size().mip_level_size(level, target.dimension());
    assert_eq!(target.format(), wgpu::TextureFormat::Rgba8Unorm);
    let row = size.width * 4;
    let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test texture readback"),
        size: u64::from(stride) * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            mip_level: level,
            ..target.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                bytes_per_row: Some(stride),
                ..Default::default()
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let mut pixels = Vec::with_capacity(row as usize * size.height as usize);
    for line in slice
        .get_mapped_range()
        .unwrap()
        .chunks_exact(stride as usize)
    {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    buffer.unmap();
    pixels
}

/// `let (device, queue) = headless_device_or_skip!();` -- ends the calling test early, with the
/// reason printed, when there is no GPU adapter.
#[cfg(test)]
macro_rules! headless_device_or_skip {
    () => {
        match $crate::gpu::headless_device() {
            Some(device) => device,
            None => return,
        }
    };
}
#[cfg(test)]
pub(crate) use headless_device_or_skip;

#[cfg(test)]
mod tests {
    use super::alpha_mode;
    use wgpu::CompositeAlphaMode::*;

    #[test]
    fn a_transparent_window_prefers_a_blending_mode_and_an_opaque_one_prefers_opaque() {
        let offered = [Opaque, PostMultiplied];
        assert_eq!(alpha_mode(&offered, true), PostMultiplied);
        assert_eq!(
            alpha_mode(&[Opaque, PreMultiplied, PostMultiplied], true),
            PreMultiplied
        );
        assert_eq!(alpha_mode(&offered, false), Opaque);
        // Nothing preferred is offered: the surface's first mode, and `Auto` when it offers none.
        assert_eq!(alpha_mode(&[Inherit], true), Inherit);
        assert_eq!(alpha_mode(&[PostMultiplied], false), PostMultiplied);
        assert_eq!(alpha_mode(&[], false), Auto);
    }
}
