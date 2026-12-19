//! Pixel comparisons through the terminal layer's own rendering path.
use super::super::blit::TerminalBlit;
use super::{TerminalCopyBand, TerminalMount, queue_terminal_bands, tests::style};
use crate::app::terminal_render::TerminalTarget;
use crate::app_state::{RetainedTerminalLayer, RetainedTerminalScratch};
use heca_core::backend::{FakeBackend, PaneBackend, TerminalDamage, TerminalRowRange};
use heca_core::layout::{Point, Rectangle, Size};
use heca_renderer::{
    backdrop::Backdrop,
    gpu::{headless_device, rgba8_pixels},
    primitive::PrimitiveRenderer,
    terminal::{TerminalRenderer, TerminalStyle},
    text::TextRenderer,
};

const SIDE: u32 = 64;
const STRIDE: u32 = SIDE * 4;
const SCALE: f64 = 2.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct TerminalFrame {
    device: wgpu::Device,
    queue: wgpu::Queue,
    primitives: PrimitiveRenderer,
    text: TextRenderer,
}

impl TerminalFrame {
    fn new() -> Option<Self> {
        let (device, queue) = headless_device()?;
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
    ) -> (Vec<TerminalCopyBand>, RetainedTerminalScratch) {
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
            SIDE,
        );
        self.primitives
            .render(&self.device, scratch.view(), &mut encoder);
        self.text
            .render(&self.queue, scratch.view(), &mut encoder, None);
        self.queue.submit([encoder.finish()]);
        (bands, scratch)
    }

    fn composite(
        &self,
        layer: &RetainedTerminalLayer,
        backdrop: &Backdrop,
        scratch: &RetainedTerminalScratch,
        bands: &[TerminalCopyBand],
        clip: Option<Rectangle>,
    ) -> Vec<u8> {
        let output = RetainedTerminalScratch::new(&self.device, FORMAT, SIDE, SIDE);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        super::copy_terminal_bands(&mut encoder, scratch.texture(), layer.texture(), bands);
        let side = SIDE as f32;
        let logical = f64::from(side) / SCALE;
        TerminalBlit {
            device: &self.device,
            queue: &self.queue,
            backdrop,
            target: &TerminalTarget {
                view: output.view(),
                stencil: None,
            },
            viewport_px: (side, side),
            scale: SCALE as f32,
        }
        .draw(
            &mut encoder,
            layer.view(),
            Rectangle::from_size(Size::new(logical, logical)),
            clip,
            1.0,
        );
        self.queue.submit([encoder.finish()]);
        rgba8_pixels(&self.device, &self.queue, output.texture())
    }
}

fn compare_bands(cases: &[(usize, u32, u32)]) {
    compare_surface(cases, 1.875, 32.0);
}

fn compare_surface(cases: &[(usize, u32, u32)], inset: f64, height: f64) {
    let Some(mut frame) = TerminalFrame::new() else {
        return;
    };
    // Distinct opaque cell fills expose a missing neighbour over a non-empty base.
    let mut snapshot = FakeBackend::with_cell_size(3, 4, 8.0, 7.0625)
        .terminal_snapshot()
        .unwrap();
    for (row, line) in snapshot.lines.iter_mut().enumerate() {
        line.cells[0].bg = [0.2 * (row + 1) as f32, 0.4, 0.6, 1.0];
    }
    let mut mount = TerminalMount {
        content_rect: Rectangle::new(Point::new(4.0, inset), Size::new(24.0, 28.25)),
        surface_rect: Rectangle::from_size(Size::new(32.0, height)),
        snapshot,
        damage: TerminalDamage::None,
    };
    let layer = RetainedTerminalLayer::new(&frame.device, FORMAT, SIDE, SIDE, 0);
    let backdrop = Backdrop::new(&frame.device, FORMAT);
    for alpha in [0.6, 1.0] {
        let style = style(7.0, alpha);
        let (bands, scratch) = frame.draw(&mount, &TerminalDamage::Full, style, SCALE);
        let previous = frame.composite(&layer, &backdrop, &scratch, &bands, None);
        assert!(previous.as_chunks::<4>().0.iter().all(|pixel| pixel[3] > 0));
        let mut ranges = Vec::new();
        let mut expected_bands = Vec::new();
        for &(row, top, bottom) in cases {
            // Each band must change so a missing second copy is observable.
            let cell = &mut mount.snapshot.lines[row].cells[0];
            cell.bg[1] = 1.0 - cell.bg[1];
            ranges.push(TerminalRowRange::new(row, row + 1));
            expected_bands.push(TerminalCopyBand {
                y: top,
                height: bottom - top,
            });
        }
        let (bands, scratch) = frame.draw(&mount, &TerminalDamage::Rows(ranges), style, SCALE);
        assert_eq!(bands, expected_bands);
        let partial = frame.composite(&layer, &backdrop, &scratch, &bands, None);
        // Crop the left edge through the changed cells. Pixels inside must
        // match the full scene at their original coordinates, not stretch.
        let clip = Rectangle::new(Point::new(6.0, 0.0), Size::new(26.0, 32.0));
        let cropped = frame.composite(&layer, &backdrop, &scratch, &[], Some(clip));
        let (bands, scratch) = frame.draw(&mount, &TerminalDamage::Full, style, SCALE);
        let full = frame.composite(&layer, &backdrop, &scratch, &bands, None);
        for band in expected_bands {
            let start = (band.y * STRIDE) as usize;
            let end = ((band.y + band.height) * STRIDE) as usize;
            assert!(previous[start..end] != full[start..end]);
        }
        let edge = (clip.loc.x * SCALE) as usize * 4;
        for (y, expected) in full.as_chunks::<{ STRIDE as usize }>().0.iter().enumerate() {
            let offset = y * STRIDE as usize;
            let end = offset + STRIDE as usize;
            assert_eq!(&partial[offset..end], expected, "y {y}, alpha {alpha}");
            assert!(cropped[offset..offset + edge].iter().all(|&b| b == 0));
            assert_eq!(
                &cropped[offset + edge..end],
                &expected[edge..],
                "crop at y {y}"
            );
        }
    }
}

#[test]
fn terminal_band_interior_preserves_neighbouring_pixels() {
    compare_bands(&[(1, 17, 32)]);
    compare_bands(&[(2, 32, 47)]);
}

#[test]
fn terminal_band_edges_preserve_surface_padding() {
    compare_bands(&[(0, 3, 18)]);
    compare_bands(&[(3, 46, 61)]);
}

#[test]
fn terminal_band_copies_disjoint_rows_in_one_frame() {
    compare_bands(&[(0, 3, 18), (3, 46, 61)]);
}

#[test]
fn terminal_band_follows_the_rounded_texture_height() {
    // The dirty row ends at logical y=23. On a 64-pixel target the
    // projection covers pixel 46 even though the nominal scale stops at 46.
    compare_surface(&[(2, 32, 47)], 1.8125, 31.6);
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
    let (_, scratch) = frame.draw(mount, &mount.damage, style(font, 0.0), scale);
    let rgba = rgba8_pixels(&frame.device, &frame.queue, scratch.texture());
    // Isolate one glyph away from the texture edges. Include ink extending
    // beyond either side of its cell and ignore only pixels outside the target.
    let mut reference = mount.clone();
    reference.snapshot.cols = 1;
    reference.snapshot.lines[0].cells.truncate(1);
    let center = SIDE / 2;
    reference.content_rect.loc.x = f64::from(center) * mount.surface_rect.size.w / f64::from(SIDE);
    reference.content_rect.size.w = f64::from(mount.snapshot.cell_w);
    let (_, single) = frame.draw(&reference, &TerminalDamage::Full, style(font, 0.0), scale);
    let mask = rgba8_pixels(&frame.device, &frame.queue, single.texture());
    let mut visible = false;
    for (index, pixel) in mask.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] == 0 {
            continue;
        }
        visible = true;
        let y = index / SIDE as usize;
        let dx = (index % SIDE as usize) as i32 - center as i32;
        for col in 0..mount.snapshot.cols {
            let x = (col as f32 * advance).round() as i32 + dx;
            if (0..SIDE as i32).contains(&x) {
                assert!(
                    rgba[y * STRIDE as usize + x as usize * 4 + 3] != 0,
                    "missing ink for {letter}, font {font} at scale {scale}, cell {col}, offset {dx}, y {y}"
                );
            }
        }
    }
    assert!(visible, "reference glyph is blank");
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

#[test]
fn splitting_a_terminal_run_keeps_the_last_glyph_in_place() {
    let Some(mut frame) = TerminalFrame::new() else {
        return;
    };
    let scale = 1.25;
    let mut mount = repeated_run("r", 5, 7.1 * scale as f32, scale);
    mount.content_rect.loc.x = 4.0;
    let mut render = |mount: &TerminalMount| {
        let (_, scratch) = frame.draw(mount, &TerminalDamage::Full, style(12.0, 0.0), scale);
        rgba8_pixels(&frame.device, &frame.queue, scratch.texture())
    };
    let whole = render(&mount);
    mount.snapshot.lines[0].cells[2].text.clear();
    let split = render(&mount);
    // Column four begins at 40.5 physical pixels. Splitting before column
    // three must not change which side of that boundary is chosen.
    let mut visible = false;
    for (before, after) in whole
        .as_chunks::<{ STRIDE as usize }>()
        .0
        .iter()
        .zip(split.as_chunks::<{ STRIDE as usize }>().0)
    {
        let start = 40 * 4;
        visible |= before[start..].iter().any(|&v| v != 0);
        assert_eq!(&before[start..], &after[start..], "unchanged glyph moved");
    }
    assert!(visible);
}
