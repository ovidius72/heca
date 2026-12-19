//! A view may select a smaller mip than its parent. wgpu does not expose
//! its level, so only use hardware scissors when the extent is known.

use super::{TextRenderer, pipeline::TextVertex};
use crate::clip::pixel_edges;

impl TextRenderer {
    pub(super) fn attachment_size(&self, view: &wgpu::TextureView) -> Option<[u32; 2]> {
        self.target_size.or_else(|| {
            let texture = view.texture();
            (texture.mip_level_count() == 1).then(|| [texture.width(), texture.height()])
        })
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

pub(super) struct MipView {
    screen: [f32; 2],
    smallest: [f32; 2],
    largest: [f32; 2],
    scale: f32,
}

impl MipView {
    pub(super) fn new(view: &wgpu::TextureView, screen: [f32; 2], scale: f32) -> Self {
        let texture = view.texture();
        let size = texture.size();
        let last = size.mip_level_size(texture.mip_level_count() - 1, texture.dimension());
        Self {
            screen,
            smallest: [last.width as f32, last.height as f32],
            largest: [size.width as f32, size.height as f32],
            scale,
        }
    }

    /// Reject a quad only if it misses the clip for *every* possible mip.
    /// The fragment shader tests exact pixel coverage on the selected level.
    pub(super) fn visible<'a>(
        &self,
        vertices: &'a [TextVertex],
        clip: Option<[f32; 4]>,
    ) -> impl Iterator<Item = [MipVertex; 4]> + 'a {
        let edges = clip.map_or([0., 0., f32::MAX, f32::MAX], |c| pixel_edges(c, self.scale));
        let bounds = [0, 1].map(|i| {
            let lo = edges[i].max(0.) / self.largest[i] * self.screen[i];
            let hi = (edges[i + 2] / self.smallest[i]).min(1.) * self.screen[i];
            (lo, hi)
        });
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
        let view = MipView {
            screen: [64.; 2],
            smallest: [32.; 2],
            largest: [64.; 2],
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
