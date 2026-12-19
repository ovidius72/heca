//! Text geometry in whole quads. Passes in one frame may share a command
//! encoder, so their vertex data must remain distinct until submission.

use super::pipeline::TextVertex;
use super::target::{MipVertex, MipView};
use crate::clip::scissor_px;
use std::ops::Range;
use wgpu::util::DeviceExt;

type Quad = [TextVertex; 4];
const QUAD_BYTES: u64 = size_of::<Quad>() as u64;
const INDICES_PER_QUAD: u32 = 6;
const PAGE_BYTES: u64 = 4 * 1024 * 1024;

pub(super) struct DrawRange {
    pub(super) quads: Range<usize>,
    pub(super) clip: Option<[f32; 4]>,
}

pub(super) struct Geometry {
    device: wgpu::Device,
    pages: Vec<wgpu::Buffer>,
    indices: wgpu::Buffer,
    capacity: usize,
    used: usize,
    previous_pages: usize,
}

impl Geometry {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self::with_budget(device, PAGE_BYTES)
    }

    fn with_budget(device: &wgpu::Device, bytes: u64) -> Self {
        // Indices use less space than vertices and repeat on every page.
        let capacity = (bytes.min(device.limits().max_buffer_size) / QUAD_BYTES) as usize;
        assert!(capacity > 0);
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("text quad indices"),
            contents: bytemuck::cast_slice(&crate::gpu::quad_indices(capacity)),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            device: device.clone(),
            pages: Vec::new(),
            indices,
            capacity,
            used: 0,
            previous_pages: 0,
        }
    }

    pub(super) fn begin_frame(&mut self) {
        // Also trim for existing clients that only call begin_frame.
        self.end_frame();
        self.previous_pages = self.used.div_ceil(self.capacity);
        self.used = 0;
    }

    pub(super) fn end_frame(&mut self) -> bool {
        // Bridge one partial repaint between full frames. Two light frames
        // release the peak, even if rendering then stops while hidden.
        let pages = self.used.div_ceil(self.capacity);
        let keep = pages.max(self.previous_pages).max(1);
        let trimmed = self.pages.len() > keep;
        self.pages.truncate(keep);
        trimmed
    }

    pub(super) fn draw_mip(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        vertices: &[TextVertex],
        draws: &[DrawRange],
        mip: &MipView,
    ) {
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let capacity = self.capacity * size_of::<Quad>() / size_of::<[MipVertex; 4]>();
        assert!(capacity > 0);
        let mut visible = draws.iter().flat_map(|draw| {
            mip.visible(
                &vertices[draw.quads.start * 4..draw.quads.end * 4],
                draw.clip,
            )
        });
        let mut page = Vec::new();
        loop {
            page.clear();
            page.extend(visible.by_ref().take(capacity));
            if page.is_empty() {
                break;
            }
            let buffer = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("text mip vertices"),
                    contents: bytemuck::cast_slice(&page),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw_indexed(0..page.len() as u32 * INDICES_PER_QUAD, 0, 0..1);
        }
    }

    pub(super) fn draw(
        &mut self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        vertices: &[TextVertex],
        draws: &[DrawRange],
        scale: f32,
        size: [u32; 2],
    ) {
        let (quads, tail) = vertices.as_chunks::<4>();
        debug_assert!(tail.is_empty());
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut first = 0;
        while first < quads.len() {
            let page = self.used / self.capacity;
            let offset = self.used % self.capacity;
            if page == self.pages.len() {
                self.pages
                    .push(self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("text vertices"),
                        size: self.capacity as u64 * QUAD_BYTES,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
            }
            let end = quads.len().min(first + self.capacity - offset);
            let start_byte = offset as u64 * QUAD_BYTES;
            let buffer = &self.pages[page];
            queue.write_buffer(buffer, start_byte, bytemuck::cast_slice(&quads[first..end]));
            pass.set_vertex_buffer(0, buffer.slice(start_byte..));
            // A label can straddle two pages. Preserve its clip and rebase
            // both pieces to the corresponding slice of the vertex buffer.
            let start = draws.partition_point(|draw| draw.quads.end <= first);
            for draw in draws[start..].iter().take_while(|d| d.quads.start < end) {
                let (x, y, w, h) = draw
                    .clip
                    .map_or((0, 0, size[0], size[1]), |c| scissor_px(c, scale, size));
                if w == 0 || h == 0 {
                    continue;
                }
                pass.set_scissor_rect(x, y, w, h);
                let local = |q: usize| (q - first) as u32 * INDICES_PER_QUAD;
                pass.draw_indexed(
                    local(draw.quads.start.max(first))..local(draw.quads.end.min(end)),
                    0,
                    0..1,
                );
            }
            self.used += end - first;
            first = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextRenderer;

    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    fn submit(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &mut TextRenderer,
        dense: bool,
    ) -> (wgpu::Texture, bool) {
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("two text passes"),
            size: wgpu::Extent3d {
                width: 128,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        renderer.begin_frame();
        renderer.set_clip(None);
        renderer.queue_text("A", 0.0, 0.0, 16.0, [1.0; 4]);
        renderer.render(queue, &view, &mut encoder, None);
        if dense {
            renderer.set_clip(Some([0.0, 32.0, 44.0, 32.0]));
            renderer.queue_text("MMMMMMMM", 0.0, 32.0, 16.0, [1.0; 4]);
            renderer.set_clip(None);
            renderer.queue_text("B", 96.0, 32.0, 16.0, [1.0; 4]);
            renderer.render(queue, &view, &mut encoder, None);
        }
        queue.submit([encoder.finish()]);
        (target, renderer.end_frame())
    }

    #[test]
    fn small_pages_preserve_every_pass_and_split_clipped_labels() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = TextRenderer::new(&device, FORMAT);
        renderer.set_screen_size(&queue, 128.0, 64.0);
        let draw = |renderer: &mut TextRenderer, dense| {
            crate::gpu::rgba8_pixels(&device, &queue, &submit(&device, &queue, renderer, dense).0)
        };
        let expected = draw(&mut renderer, true);
        let rows = expected.as_chunks::<512>().0;
        assert!(rows[..32].iter().flatten().any(|&v| v != 0));
        assert!(
            rows[32..]
                .iter()
                .any(|row| row[..44 * 4].iter().any(|&v| v != 0))
        );
        assert!(
            rows[32..]
                .iter()
                .all(|row| row[44 * 4..96 * 4].iter().all(|&v| v == 0))
        );
        assert!(
            rows[32..]
                .iter()
                .any(|row| row[96 * 4..].iter().any(|&v| v != 0))
        );
        for capacity in [1, 2, 3, 5, 9] {
            renderer.geometry = Geometry::with_budget(&device, QUAD_BYTES * capacity);
            for _ in 0..2 {
                assert!(
                    expected == draw(&mut renderer, true),
                    "corrupted output at capacity {capacity}"
                );
            }
        }
    }

    #[test]
    fn a_single_light_frame_reuses_pages_but_two_release_them() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = TextRenderer::new(&device, FORMAT);
        renderer.set_screen_size(&queue, 128.0, 64.0);
        // A light redraw between full ones must not discard the second page.
        renderer.geometry = Geometry::with_budget(&device, QUAD_BYTES * 5);
        submit(&device, &queue, &mut renderer, true);
        let second = renderer.geometry.pages[1].clone();
        submit(&device, &queue, &mut renderer, false);
        submit(&device, &queue, &mut renderer, true);
        assert_eq!(renderer.geometry.pages[1], second);
        assert!(!submit(&device, &queue, &mut renderer, false).1);
        assert!(submit(&device, &queue, &mut renderer, false).1);
        assert_eq!(renderer.geometry.pages.len(), 1);
    }

    #[test]
    fn skipped_frames_release_pages_without_running_host_callbacks() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = TextRenderer::new(&device, FORMAT);
        renderer.set_screen_size(&queue, 128.0, 64.0);
        renderer.geometry = Geometry::with_budget(&device, QUAD_BYTES * 5);
        // With no new submission or readback, wgpu still needs a poll to
        // retire completed work. Register after the GPU is idle so a slow
        // adapter cannot turn this into a race with command execution.
        submit(&device, &queue, &mut renderer, true);
        assert_eq!(renderer.geometry.pages.len(), 2);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        queue.on_submitted_work_done(move || {
            let _ = tx.send(());
        });
        for expected in [false, true] {
            renderer.begin_frame();
            assert_eq!(renderer.end_frame(), expected);
        }
        assert_eq!(renderer.geometry.pages.len(), 1);
        assert!(rx.try_recv().is_err(), "renderer ran a host callback");
        device.poll(wgpu::PollType::Poll).unwrap();
        assert!(rx.try_recv().is_ok());
    }
}
