//! Resolve projection before caching quads. A view can select a smaller mip
//! than its parent, whose dimensions must never be used as a scissor there.

use super::TextRenderer;

impl TextRenderer {
    pub(super) fn attachment_size(&self, view: &wgpu::TextureView) -> Option<[u32; 2]> {
        self.target_size.or_else(|| {
            let texture = view.texture();
            (texture.mip_level_count() == 1).then(|| [texture.width(), texture.height()])
        })
    }
}
