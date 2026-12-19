//! Compare every pixel the retained layer will copy with a complete redraw.
use super::{TerminalMount, queue_terminal_bands, tests::style};
use crate::app_state::RetainedTerminalScratch;
use heca_core::backend::{FakeBackend, PaneBackend, TerminalDamage, TerminalRowRange};
use heca_core::layout::{Point, Rectangle, Size};
use heca_renderer::{primitive::PrimitiveRenderer, terminal::TerminalRenderer, text::TextRenderer};

const SIDE: u32 = 64;
const STRIDE: u32 = SIDE * 4;
const SCALE: f64 = 2.0;

fn pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scratch: &RetainedTerminalScratch,
    mut encoder: wgpu::CommandEncoder,
) -> Vec<u8> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("terminal band readback"),
        size: u64::from(STRIDE * SIDE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        scratch.texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                bytes_per_row: Some(STRIDE),
                ..Default::default()
            },
        },
        scratch.texture().size(),
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    buffer.slice(..).get_mapped_range().unwrap().to_vec()
}

fn compare_bands(cases: &[(usize, u32, u32)]) {
    let instance = wgpu::Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("SKIPPED: no GPU adapter for terminal band readback");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut primitives = PrimitiveRenderer::new(&device, format);
    let mut text = TextRenderer::new(&device, format);
    primitives.set_screen_size(&queue, 32.0, 32.0);
    text.set_screen_size(&queue, 32.0, 32.0);
    text.set_scale_factor(SCALE);
    text.set_target_size(SIDE, SIDE);
    // At 2x the four rows span physical y = 3.75 .. 60.25. Distinct opaque
    // cell fills expose a missing neighbour even over a non-empty base.
    let mut snapshot = FakeBackend::with_cell_size(3, 4, 8.0, 7.0625)
        .terminal_snapshot()
        .unwrap();
    for (row, line) in snapshot.lines.iter_mut().enumerate() {
        line.cells[0].bg = [0.2 * (row + 1) as f32, 0.4, 0.6, 1.0];
    }
    let mount = TerminalMount {
        content_rect: Rectangle::new(Point::new(4.0, 1.875), Size::new(24.0, 28.25)),
        surface_rect: Rectangle::from_size(Size::new(32.0, 32.0)),
        snapshot,
        damage: TerminalDamage::None,
    };
    for alpha in [0.6, 1.0] {
        let mut draw = |damage| {
            // A fresh transparent target prevents previous draws from masking a seam.
            let scratch = RetainedTerminalScratch::new(&device, format, SIDE, SIDE);
            let mut encoder = device.create_command_encoder(&Default::default());
            let bands = queue_terminal_bands(
                &mut TerminalRenderer::new(&mut text, &mut primitives),
                &mount,
                &damage,
                style(7.0, alpha),
                SCALE,
                SIDE,
            );
            primitives.render(&device, scratch.view(), &mut encoder);
            text.render(&queue, scratch.view(), &mut encoder, None);
            (bands, pixels(&device, &queue, &scratch, encoder))
        };
        let (_, full) = draw(TerminalDamage::Full);
        assert!(full.as_chunks::<4>().0.iter().all(|pixel| pixel[3] > 0));
        for &(row, top, bottom) in cases {
            let (bands, partial) = draw(TerminalDamage::Rows(vec![TerminalRowRange::new(
                row,
                row + 1,
            )]));
            assert_eq!(bands.len(), 1);
            assert_eq!((bands[0].y, bands[0].height), (top, bottom - top));
            for y in top..bottom {
                let line = (y * STRIDE) as usize..((y + 1) * STRIDE) as usize;
                assert_eq!(
                    &partial[line.clone()],
                    &full[line],
                    "row {row}, y {y}, alpha {alpha}"
                );
            }
        }
    }
}

#[test]
fn terminal_band_interior_preserves_neighbouring_pixels() {
    compare_bands(&[(1, 17, 32), (2, 32, 47)]);
}

#[test]
fn terminal_band_edges_preserve_surface_padding() {
    compare_bands(&[(0, 3, 18), (3, 46, 61)]);
}
