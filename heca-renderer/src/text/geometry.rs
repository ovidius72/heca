//! Text geometry in whole quads. Passes in one frame may share a command
//! encoder, so their vertex data must remain distinct until submission.

use super::emit::EMIT_EVICT_AFTER;
use super::pipeline::TextVertex;
use crate::clip::{combine_clip, frame_damage, scissor_px};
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
    recent_pages: [usize; EMIT_EVICT_AFTER as usize],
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
            recent_pages: [0; EMIT_EVICT_AFTER as usize],
        }
    }

    pub(super) fn begin_frame(&mut self) {
        // Full and partial repaints can alternate. Keep the high-water mark
        // over the same short window as the emitted glyphs, plus one base page.
        self.recent_pages.rotate_right(1);
        self.recent_pages[0] = self.used.div_ceil(self.capacity);
        self.pages
            .truncate(self.recent_pages.into_iter().max().unwrap_or(0).max(1));
        self.used = 0;
    }

    pub(super) fn draw(
        &mut self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        vertices: &[TextVertex],
        draws: &[DrawRange],
        scale: f32,
        target: [u32; 2],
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
                let (x, y, w, h) = combine_clip(frame_damage(), draw.clip)
                    .map_or((0, 0, target[0], target[1]), |c| {
                        scissor_px(c, scale, target)
                    });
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

    #[test]
    fn small_pages_preserve_every_pass_and_split_clipped_labels() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer = TextRenderer::new(&device, format);
        renderer.set_screen_size(&queue, 128.0, 64.0);
        let draw = |renderer: &mut TextRenderer, dense: bool| {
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
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = target.create_view(&Default::default());
            let mut encoder = device.create_command_encoder(&Default::default());
            renderer.begin_frame();
            renderer.set_clip(None);
            renderer.queue_text("A", 0.0, 0.0, 16.0, [1.0; 4]);
            renderer.render(&queue, &view, &mut encoder, None);
            if dense {
                renderer.set_clip(Some([0.0, 32.0, 44.0, 32.0]));
                renderer.queue_text("MMMMMMMM", 0.0, 32.0, 16.0, [1.0; 4]);
                renderer.set_clip(None);
                renderer.queue_text("B", 96.0, 32.0, 16.0, [1.0; 4]);
                renderer.render(&queue, &view, &mut encoder, None);
            }
            queue.submit([encoder.finish()]);
            crate::gpu::rgba8_pixels(&device, &queue, &target)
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
        // A light redraw between full ones must not discard the second page.
        renderer.geometry = Geometry::with_budget(&device, QUAD_BYTES * 5);
        assert!(expected == draw(&mut renderer, true));
        let second = renderer.geometry.pages[1].clone();
        draw(&mut renderer, false);
        assert!(expected == draw(&mut renderer, true));
        assert_eq!(renderer.geometry.pages[1], second);
        for _ in 0..=EMIT_EVICT_AFTER {
            renderer.begin_frame();
        }
        assert_eq!(renderer.geometry.pages.len(), 1);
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
}
