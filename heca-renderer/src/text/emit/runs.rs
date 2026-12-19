//! **One terminal row-run to glyph quads**: shape the whole run so ligatures can form, then snap
//! every glyph back to its cell.

use super::{Emitted, Ink, glyph_quad};
use crate::text::TextBox;
use crate::text::TextRenderer;
use crate::text::layout::{LabelKey, RunGlyph, RunLayout};
use crate::text::pipeline::TextVertex;
use crate::text::queue::TextCommand;
use crate::text::shape;

impl TextRenderer {
    /// Match the shader projection even when the target rounds up to whole pixels.
    /// Font rasterization still uses the nominal display scale.
    pub(super) fn run_scale_x(&self) -> f32 {
        self.target_size.map_or(self.scale_factor as f32, |size| {
            size[0] as f32 / self.screen_width
        })
    }

    /// Emit one terminal row-run: shape the whole run text together (so OpenType
    /// ligatures/contextual alternates can form across cells), then snap every
    /// glyph back to its originating cell column so the monospace grid is exact.
    /// Shaping is reused from `run_layout_cache` on a hit.
    pub(super) fn build_run_emission(
        &mut self,
        queue: &wgpu::Queue,
        cmd: &TextCommand,
        scaled_size: f32,
        scale: f32,
    ) -> Emitted {
        let run = cmd
            .run
            .as_ref()
            .expect("build_run_emission requires run info");
        let key = LabelKey {
            text: cmd.text.clone(),
            size_bits: scaled_size.to_bits(),
            weight: cmd.weight,
            letter_spacing_bits: 0,
            icon: false,
            italic: cmd.italic,
            font_family: cmd.font_family.clone(),
            ligatures: run.ligatures,
        };

        if !self.run_layout_cache.contains_key(&key) {
            // The run's whole text is shaped at once, so ligatures can form across cells.
            let face = shape::Face {
                family: cmd.font_family.as_deref().unwrap_or(&self.font_family),
                weight: cmd.weight,
                italic: cmd.italic,
                letter_spacing: 0.0,
                ligatures: run.ligatures,
            };
            let buffer = shape::shape(&mut self.font_system, &cmd.text, scaled_size, &face);

            // The shaper places a whole run. Rebase each cell's pen once,
            // preserving the offsets of all glyphs within that cell.
            let last_col = run.byte_cols.last().copied().unwrap_or(0);
            let mut line_top = 0.0f32;
            let mut line_height = 0.0f32;
            let column = |start: usize| run.byte_cols.get(start).copied().unwrap_or(last_col);
            let mut glyphs = Vec::new();
            for layout_run in buffer.layout_runs() {
                line_top = layout_run.line_top;
                line_height = layout_run.line_height;
                let pens = CellPens::new(layout_run.glyphs.iter().map(|g| (column(g.start), g.x)));
                for glyph in layout_run.glyphs {
                    let col = column(glyph.start);
                    let physical = glyph.physical((pens.shift(col), layout_run.line_y), 1.0);
                    let Some(ag) = self.atlas.glyph(
                        queue,
                        &mut self.font_system,
                        &mut self.swash_cache,
                        physical.cache_key,
                    ) else {
                        continue; // whitespace / no bitmap
                    };
                    glyphs.push(RunGlyph {
                        col,
                        off_x: (physical.x + ag.left) as f32,
                        top: (physical.y - ag.top) as f32,
                        w: ag.width as f32,
                        h: ag.height as f32,
                        uv: ag.uv,
                        own_colours: ag.own_colours,
                    });
                }
            }

            self.run_layout_cache.insert(
                key.clone(),
                RunLayout {
                    glyphs,
                    line_top,
                    line_height,
                    last_used: self.frame,
                },
            );
        }

        let scale_x = self.run_scale_x();
        let layout = self.run_layout_cache.get_mut(&key).expect("just inserted");
        layout.last_used = self.frame;
        if layout.glyphs.is_empty() {
            return Emitted {
                verts: Vec::new(),
                bbox: [0.0; 4],
                last_used: self.frame,
            };
        }

        // Vertical: center the stable line box within the cell height, then place each
        // glyph by its top relative to the line top (matches the generic line-box path,
        // so baselines don't jump with ascenders/descenders).
        let line_box_top = cmd.y + (cmd.h - layout.line_height / scale) * 0.5;
        let slant = shape::faux_italic_slant(layout.line_height, scale, cmd.faux_italic);

        let mut verts: Vec<TextVertex> = Vec::with_capacity(layout.glyphs.len() * 4);
        let mut ink = Ink::new();
        for g in &layout.glyphs {
            // Snap the absolute cell origin once. A fractional quad filters the atlas
            // across texels and can drop its last ink column at a half-pixel edge.
            // Rounding the advance instead would accumulate error along the row.
            let column = run.start_col + usize::from(g.col);
            let cell_x = ((cmd.x + column as f32 * run.cell_w) * scale_x).round();
            let rect = TextBox {
                x: (cell_x + g.off_x) / scale_x,
                y: line_box_top + (g.top - layout.line_top) / scale,
                w: g.w / scale_x,
                h: g.h / scale,
            };
            // Color each glyph by its own cell, so a ligature crossing a color
            // boundary keeps each half tinted as its source cell.
            let color = run
                .col_colors
                .get(g.col as usize)
                .copied()
                .unwrap_or(cmd.color);
            verts.extend(glyph_quad(rect, slant, g.uv, color, 0.0, g.own_colours));
            ink.add(rect, slant);
        }
        Emitted {
            verts,
            bbox: ink.bbox(0.0),
            last_used: self.frame,
        }
    }
}

/// A cell's leftmost pen can arrive last in right-to-left text. Resolve the
/// whole line before applying a single translation to each cell's glyphs.
struct CellPens(std::collections::HashMap<u16, f32>);

impl CellPens {
    fn new(glyphs: impl Iterator<Item = (u16, f32)>) -> Self {
        let mut pens = std::collections::HashMap::<u16, f32>::new();
        for (col, pen) in glyphs {
            pens.entry(col)
                .and_modify(|x| *x = x.min(pen))
                .or_insert(pen);
        }
        Self(pens)
    }

    fn shift(&self, col: u16) -> f32 {
        -self.0[&col]
    }
}

#[cfg(test)]
mod tests {
    use super::CellPens;

    #[test]
    fn terminal_runs_use_display_scale_until_given_an_explicit_target() {
        let (device, queue) = crate::gpu::headless_device_or_skip!();
        let mut renderer = super::TextRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        renderer.set_screen_size(&queue, 800.0, 600.0);
        renderer.set_scale_factor(1.25);
        assert_eq!(renderer.run_scale_x(), 1.25);
        renderer.set_target_size(1, 1);
        assert_eq!(renderer.run_scale_x(), 1.0 / 800.0);
    }

    #[test]
    fn glyphs_in_one_cell_keep_their_shaped_distance_in_both_directions() {
        let left = (1, 7.75_f32);
        let right = (1, 11.25_f32);
        let next = (2, 16.5_f32);
        for order in [[left, right, next], [next, right, left]] {
            let pens = CellPens::new(order.into_iter());
            let placed = |(col, pen): (u16, f32)| pen + pens.shift(col);
            assert_eq!(placed(left), 0.0);
            assert_eq!(placed(right), 3.5);
            assert_eq!(placed(next), 0.0);
        }
    }
}
