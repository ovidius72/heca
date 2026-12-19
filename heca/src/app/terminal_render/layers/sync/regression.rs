//! Pixel comparisons through the terminal layer's own rendering path.
use super::{TerminalCopyBand, TerminalMount, queue_terminal_bands, tests::style};
use crate::app_state::RetainedTerminalScratch;
use heca_core::backend::{FakeBackend, PaneBackend, TerminalDamage, TerminalRowRange};
use heca_core::layout::{Point, Rectangle, Size};
use heca_renderer::{
    primitive::PrimitiveRenderer,
    terminal::{TerminalRenderer, TerminalStyle},
    text::TextRenderer,
};

const SIDE: u32 = 64;
const STRIDE: u32 = SIDE * 4;
const SCALE: f64 = 2.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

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

struct TerminalFrame {
    device: wgpu::Device,
    queue: wgpu::Queue,
    primitives: PrimitiveRenderer,
    text: TextRenderer,
}

impl TerminalFrame {
    fn new() -> Option<Self> {
        let instance = wgpu::Instance::default();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("SKIPPED: no GPU adapter for terminal readback");
            return None;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        Some(Self {
            primitives: PrimitiveRenderer::new(&device, FORMAT),
            text: TextRenderer::new(&device, FORMAT),
            device,
            queue,
        })
    }

    fn draw(
        &mut self,
        mount: &TerminalMount,
        damage: &TerminalDamage,
        style: TerminalStyle<'_>,
        scale: f64,
    ) -> (Vec<TerminalCopyBand>, Vec<u8>) {
        let size = mount.surface_rect.size;
        self.primitives
            .set_screen_size(&self.queue, size.w as f32, size.h as f32);
        self.text
            .set_screen_size(&self.queue, size.w as f32, size.h as f32);
        self.text.set_scale_factor(scale);
        self.text.set_target_size(SIDE, SIDE);
        self.text.begin_frame();
        // A fresh transparent target prevents previous draws from masking a seam.
        let scratch = RetainedTerminalScratch::new(&self.device, FORMAT, SIDE, SIDE);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let bands = queue_terminal_bands(
            &mut TerminalRenderer::new(&mut self.text, &mut self.primitives),
            mount,
            damage,
            style,
            scale,
            SIDE,
        );
        self.primitives
            .render(&self.device, scratch.view(), &mut encoder);
        self.text
            .render(&self.queue, scratch.view(), &mut encoder, None);
        (bands, pixels(&self.device, &self.queue, &scratch, encoder))
    }
}

fn compare_bands(cases: &[(usize, u32, u32)]) {
    let Some(mut frame) = TerminalFrame::new() else {
        return;
    };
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
        let mut draw = |damage| frame.draw(&mount, &damage, style(7.0, alpha), SCALE);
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

fn repeated_run(letter: &str, cols: usize, advance: f32, scale: f64) -> TerminalMount {
    let side = SIDE as f64 / scale;
    let mut snapshot = FakeBackend::with_cell_size(cols, 1, advance / scale as f32, side as f32)
        .terminal_snapshot()
        .unwrap();
    for cell in &mut snapshot.lines[0].cells {
        letter.clone_into(&mut cell.text);
    }
    let width = f64::from(snapshot.cell_w) * snapshot.cols as f64;
    TerminalMount {
        content_rect: Rectangle::from_size(Size::new(width, side)),
        surface_rect: Rectangle::from_size(Size::new(side, side)),
        snapshot,
        damage: TerminalDamage::Full,
    }
}

/// Compare the ink of each copy with the first glyph at an integer origin.
/// A transparent background isolates the glyph mask from the cell fill.
fn check_ink(frame: &mut TerminalFrame, mount: &TerminalMount, scale: f64, font: f32) -> Vec<u8> {
    let advance = mount.snapshot.cell_w * (SIDE as f32 / mount.surface_rect.size.w as f32);
    let letter = &mount.snapshot.lines[0].cells[0].text;
    let (_, rgba) = frame.draw(mount, &mount.damage, style(font, 0.0), scale);
    let (rows, _) = rgba.as_chunks::<{ STRIDE as usize }>();
    let ink = |x: usize| rows.iter().any(|row| row[x * 4 + 3] != 0);
    let columns = 0..advance as usize;
    assert!(columns.clone().any(ink), "reference glyph is blank");
    for col in 1..mount.snapshot.cols {
        let origin = (col as f32 * advance).round() as usize;
        for x in columns.clone().filter(|&x| ink(x)) {
            assert!(
                ink(origin + x),
                "missing ink for {letter}, font {font} at scale {scale}, cell {col}, column {x}"
            );
        }
    }
    rgba
}

#[test]
fn fractional_terminal_cells_keep_every_ink_column() {
    let Some(mut frame) = TerminalFrame::new() else {
        return;
    };
    for scale in [2.0, 1.5, 1.25, 1.0] {
        frame.text.set_scale_factor(scale);
        for font in [12.0, 13.0, 14.0, 15.0, 16.0, 17.0] {
            let family = style(font, 0.0).families.normal;
            let (width, _) = frame.text.measure_monospace_cell(font, family).unwrap();
            // The middle cell starts on a half pixel, the next on a whole pixel.
            let advance = (width * scale as f32).floor() - 0.5;
            for letter in ["r", "H", "g", "p", "W"] {
                let mount = repeated_run(letter, 3, advance, scale);
                check_ink(&mut frame, &mount, scale, font);
            }
        }
    }
}

#[test]
fn terminal_ink_follows_the_projection_when_texture_width_rounds_up() {
    let Some(mut frame) = TerminalFrame::new() else {
        return;
    };
    let scale = 1.25;
    let mut mount = repeated_run("r", 5, 11.375, scale);
    // Keep the text and target identical so a stale geometry cache is visible.
    let [before, after] = [SIDE as f64 / scale, 50.5].map(|width| {
        mount.surface_rect.size.w = width;
        assert_eq!(
            super::retained_terminal_texture_size(mount.surface_rect, scale).width,
            SIDE
        );
        check_ink(&mut frame, &mount, scale, 15.0)
    });
    assert!(before != after, "the projected glyphs must actually move");
}
