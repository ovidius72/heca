//! Resolve projection before caching quads. A view can select a smaller mip
//! than its parent, whose dimensions must never be used as a scissor there.

use super::{TextRenderer, pipeline::TextVertex};

impl TextRenderer {
    pub(super) fn attachment_size(&self, view: &wgpu::TextureView) -> Option<[u32; 2]> {
        self.target_size.or_else(|| {
            let texture = view.texture();
            (texture.mip_level_count() == 1).then(|| [texture.width(), texture.height()])
        })
    }
}

/// wgpu exposes no mip index on a view. For an implicit multi-mip target
/// leave the pass's default scissor intact and clip in logical space.
/// Clipping a slanted glyph can produce more than four corners.
pub(super) fn append_clipped(
    output: &mut Vec<TextVertex>,
    vertices: &[TextVertex],
    rect: [f32; 4],
    scale: f32,
) {
    let [x, y, right, bottom] = crate::clip::pixel_edges(rect, scale).map(|px| px / scale);
    let mut polygon = Vec::with_capacity(8);
    let mut next = Vec::with_capacity(8);
    for quad in vertices.as_chunks::<4>().0 {
        polygon.clear();
        polygon.extend_from_slice(quad);
        for (axis, edge, lower) in [
            (0, x, true),
            (0, right, false),
            (1, y, true),
            (1, bottom, false),
        ] {
            let Some(mut prev) = polygon.last().copied() else {
                break;
            };
            next.clear();
            let inside = |v: TextVertex| {
                if lower {
                    v.position[axis] >= edge
                } else {
                    v.position[axis] <= edge
                }
            };
            for &v in &polygon {
                if inside(prev) != inside(v) {
                    let t = (edge - prev.position[axis]) / (v.position[axis] - prev.position[axis]);
                    let lerp = |a: [f32; 2], b: [f32; 2]| {
                        std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
                    };
                    next.push(TextVertex {
                        position: lerp(prev.position, v.position),
                        texcoord: lerp(prev.texcoord, v.texcoord),
                        ..v
                    });
                }
                if inside(v) {
                    next.push(v);
                }
                prev = v;
            }
            std::mem::swap(&mut polygon, &mut next);
        }
        // Pack a triangle fan in pairs for the shared quad index buffer.
        for i in (2..polygon.len()).step_by(2) {
            output.extend([
                polygon[0],
                polygon[i - 1],
                polygon[i],
                polygon[(i + 1).min(polygon.len() - 1)],
            ]);
        }
    }
}
