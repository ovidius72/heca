//! A view may select a smaller mip than its parent. wgpu does not expose
//! its level, so only use hardware scissors when the extent is known.

use super::{TextRenderer, pipeline::TextVertex};
use crate::clip::pixel_edges;

impl TextRenderer {
    pub(super) fn projection(&self, view: &wgpu::TextureView) -> Projection {
        let (smallest, largest) = if let Some(size) = self.target_size {
            (size, size)
        } else {
            let texture = view.texture();
            let size = texture.size();
            let last = size.mip_level_size(texture.mip_level_count() - 1, texture.dimension());
            ([last.width, last.height], [size.width, size.height])
        };
        Projection {
            screen: self.screen_size,
            smallest,
            largest,
            scale: self.scale_factor as f32,
        }
    }
}

/// Pack clip edges in the same vertex stream even on one-slot devices.
/// Only implicit mip views need the wider format.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct MipVertex {
    vertex: TextVertex,
    edges: [f32; 4],
}

impl MipVertex {
    pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32,3=>Float32x4];
}

pub(super) struct Projection {
    screen: [f32; 2],
    smallest: [u32; 2],
    largest: [u32; 2],
    scale: f32,
}

impl Projection {
    pub(super) fn size(&self) -> Option<[u32; 2]> {
        (self.smallest == self.largest).then_some(self.largest)
    }

    /// Snap only when a texel can map to a target pixel. Allocation can
    /// round the native width either way. For an implicit mip, retain the
    /// display scale only if one of the actual levels can be native.
    pub(super) fn terminal_snap_scale(&self) -> Option<f32> {
        let native = self.screen[0] * self.scale;
        let rounded = native.floor()..=native.ceil();
        if let Some([width, _]) = self.size() {
            return rounded
                .contains(&(width as f32))
                .then(|| width as f32 / self.screen[0]);
        }
        let mut width = self.largest[0];
        while width >= self.smallest[0] {
            if rounded.contains(&(width as f32)) {
                return Some(self.scale);
            }
            width /= 2;
        }
        None
    }

    /// Convert a physical scissor back to the logical region it can cover.
    /// For an unknown mip, conservatively enclose all possible projections.
    fn logical_bounds(&self, edges: [f32; 4]) -> [(f32, f32); 2] {
        [0, 1].map(|i| {
            let lo = edges[i].max(0.) / self.largest[i] as f32 * self.screen[i];
            let hi = (edges[i + 2] / self.smallest[i] as f32).min(1.) * self.screen[i];
            (lo, hi)
        })
    }

    pub(super) fn outside_clip(&self, ink: [f32; 4], clip: [f32; 4]) -> bool {
        // A disjoint damage intersection must stay empty after pixel rounding.
        if clip[2] <= 0. || clip[3] <= 0. {
            return true;
        }
        self.logical_bounds(pixel_edges(clip, self.scale))
            .iter()
            .enumerate()
            .any(|(i, &(lo, hi))| ink[i] > hi || ink[i] + ink[i + 2] < lo)
    }

    /// Reject a quad only if it misses the clip for *every* possible mip.
    /// The fragment shader tests exact pixel coverage on the selected level.
    pub(super) fn visible<'a>(
        &self,
        vertices: &'a [TextVertex],
        clip: Option<[f32; 4]>,
    ) -> impl Iterator<Item = [MipVertex; 4]> + 'a {
        let edges = clip.map_or([0., 0., f32::MAX, f32::MAX], |c| pixel_edges(c, self.scale));
        let bounds = self.logical_bounds(edges);
        vertices
            .as_chunks::<4>()
            .0
            .iter()
            .filter(move |quad| {
                bounds.iter().enumerate().all(|(i, &(lo, hi))| {
                    quad.iter().any(|v| v.position[i] >= lo)
                        && quad.iter().any(|v| v.position[i] <= hi)
                })
            })
            .map(move |quad| quad.map(|vertex| MipVertex { vertex, edges }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn culling_keeps_a_glyph_visible_only_at_the_smaller_mip() {
        let view = Projection {
            screen: [64.; 2],
            smallest: [32; 2],
            largest: [64; 2],
            scale: 1.,
        };
        let vertices = [4., 12., 32.].map(|x| {
            [TextVertex {
                position: [x, 4.],
                ..bytemuck::Zeroable::zeroed()
            }; 4]
        });
        let visible: Vec<_> = view
            .visible(vertices.as_flattened(), Some([0., 0., 8., 8.]))
            .map(|q| q[0].vertex.position[0])
            .collect();
        assert_eq!(visible, [4., 12.]);
    }
}
