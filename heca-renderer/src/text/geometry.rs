//! Text geometry in whole quads. Passes in one frame may share a command
//! encoder, so their vertex data must remain distinct until submission.

use super::pipeline::TextVertex;
use super::target::{MipVertex, Projection};
use crate::clip::scissor_px;
use std::ops::Range;
use std::time::{Duration, Instant};

/// What the host needs to do after checking the transient vertex cache.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum PageTrim {
    Idle,
    CheckAt(Instant),
    Released,
}

type Quad = [TextVertex; 4];
#[cfg(test)]
const QUAD_BYTES: u64 = size_of::<Quad>() as u64;
const INDICES_PER_QUAD: u32 = 6;
// Retain pages across intermittent full redraws without keeping a burst's
// peak allocation through a long pause.
const PAGE_REUSE_INTERVAL: Duration = Duration::from_secs(1);
const PAGE_BYTES: u64 = 4 * 1024 * 1024;

pub(super) struct DrawRange {
    pub(super) widths: [f32; 3],
    pub(super) quads: Range<usize>,
    pub(super) clip: Option<[f32; 4]>,
}

pub(super) struct Geometry {
    device: wgpu::Device,
    pages: Vec<wgpu::Buffer>,
    indices: wgpu::Buffer,
    page_bytes: usize,
    used: usize,
    previous_pages: usize,
    idle_since: Option<Instant>,
}

impl Geometry {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self::with_budget(device, PAGE_BYTES)
    }

    pub(super) fn with_budget(device: &wgpu::Device, bytes: u64) -> Self {
        let (_, indices) = crate::gpu::quad_page::<TextVertex>(device, bytes);
        Self {
            device: device.clone(),
            pages: Vec::new(),
            indices,
            page_bytes: bytes.min(device.limits().max_buffer_size) as usize,
            used: 0,
            previous_pages: 0,
            idle_since: None,
        }
    }

    pub(super) fn suspend(&mut self) {
        self.pages.clear();
        self.used = 0;
        self.previous_pages = 0;
        self.idle_since = None;
    }

    pub(super) fn begin_frame(&mut self) {
        // Also trim for existing clients that only call begin_frame.
        self.end_frame();
        self.idle_since = None;
        self.previous_pages = self.used.div_ceil(self.page_bytes);
        self.used = 0;
    }

    pub(super) fn end_frame(&mut self) -> bool {
        // Bridge one partial repaint between full frames. Two light frames
        // release the peak, even if rendering then stops while hidden.
        let pages = self.used.div_ceil(self.page_bytes);
        let keep = pages.max(self.previous_pages).max(1);
        let trimmed = self.pages.len() > keep;
        self.pages.truncate(keep);
        self.idle_since = (self.pages.len() > 1).then(Instant::now);
        trimmed
    }

    pub(super) fn trim_idle_pages(&mut self, now: Instant) -> PageTrim {
        let Some(since) = self.idle_since else {
            return PageTrim::Idle;
        };
        let Some(due) = since.checked_add(PAGE_REUSE_INTERVAL) else {
            return PageTrim::Idle;
        };
        if now < due {
            return PageTrim::CheckAt(due);
        }
        // Keep the first page warm. The next frame starts a fresh allocation cycle.
        self.pages.truncate(1);
        self.idle_since = None;
        self.previous_pages = 0;
        self.used = 0;
        PageTrim::Released
    }

    // Byte offsets let differently sized vertex formats share a page.
    fn remaining<Q>(&self) -> usize {
        let bytes = self.page_bytes - self.used % self.page_bytes;
        let capacity = self.page_bytes / size_of::<Q>();
        assert!(capacity > 0);
        let room = bytes / size_of::<Q>();
        if room == 0 { capacity } else { room }
    }

    fn upload<Q: bytemuck::Pod>(
        &mut self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        quads: &[Q],
    ) {
        let bytes = bytemuck::cast_slice(quads);
        let offset = self.used % self.page_bytes;
        if offset + bytes.len() > self.page_bytes {
            self.used += self.page_bytes - offset;
        }
        let page = self.used / self.page_bytes;
        if page == self.pages.len() {
            self.pages
                .push(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("text vertices"),
                    size: self.page_bytes as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
        }
        let start = (self.used % self.page_bytes) as u64;
        let buffer = &self.pages[page];
        queue.write_buffer(buffer, start, bytes);
        pass.set_vertex_buffer(0, buffer.slice(start..start + bytes.len() as u64));
        self.used += bytes.len();
    }

    pub(super) fn draw_mip(
        &mut self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        vertices: &[TextVertex],
        draws: &[DrawRange],
        projection: &Projection,
    ) {
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut visible = draws.iter().flat_map(|draw| {
            projection.visible(
                &vertices[draw.quads.start * 4..draw.quads.end * 4],
                draw.clip,
                draw.widths,
            )
        });
        let mut page = Vec::new();
        loop {
            page.clear();
            page.extend(visible.by_ref().take(self.remaining::<[MipVertex; 4]>()));
            if page.is_empty() {
                break;
            }
            self.upload(queue, pass, &page);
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
            let end = quads.len().min(first + self.remaining::<Quad>());
            self.upload(queue, pass, &quads[first..end]);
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

    fn small_page_renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> TextRenderer {
        let mut renderer = TextRenderer::new(device, FORMAT);
        renderer.set_screen_size(queue, 128.0, 64.0);
        renderer.geometry = Geometry::with_budget(device, QUAD_BYTES * 5);
        renderer
    }

    #[test]
    fn a_single_light_frame_reuses_pages_but_two_release_them() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = small_page_renderer(&device, &queue);
        submit(&device, &queue, &mut renderer, true);
        let second = renderer.geometry.pages[1].clone();
        submit(&device, &queue, &mut renderer, false);
        let pause = renderer.geometry.idle_since.unwrap() + Duration::from_millis(200);
        assert!(matches!(
            renderer.trim_idle_pages(pause),
            PageTrim::CheckAt(_)
        ));
        submit(&device, &queue, &mut renderer, true);
        assert_eq!(renderer.geometry.pages[1], second);
        assert!(!submit(&device, &queue, &mut renderer, false).1);
        assert!(submit(&device, &queue, &mut renderer, false).1);
        assert_eq!(renderer.geometry.pages.len(), 1);
    }

    #[test]
    fn idle_after_one_light_frame_releases_the_peak_without_another_draw() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = small_page_renderer(&device, &queue);
        submit(&device, &queue, &mut renderer, true);
        submit(&device, &queue, &mut renderer, false);
        assert_eq!(renderer.geometry.pages.len(), 2);
        let since = renderer.geometry.idle_since.unwrap();
        let due = since + PAGE_REUSE_INTERVAL;
        assert_eq!(renderer.trim_idle_pages(since), PageTrim::CheckAt(due));
        assert_eq!(renderer.trim_idle_pages(due), PageTrim::Released);
        assert_eq!(renderer.trim_idle_pages(due), PageTrim::Idle);
        assert_eq!(renderer.geometry.pages.len(), 1);
    }

    #[test]
    fn suspension_drops_peak_pages_without_an_extra_redraw() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = small_page_renderer(&device, &queue);
        submit(&device, &queue, &mut renderer, true);
        assert_eq!(renderer.geometry.pages.len(), 2);
        renderer.suspend();
        assert!(renderer.geometry.pages.is_empty());
        submit(&device, &queue, &mut renderer, false);
        assert_eq!(renderer.geometry.pages.len(), 1);
    }

    #[test]
    fn skipped_frames_release_pages_without_running_host_callbacks() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = small_page_renderer(&device, &queue);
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
