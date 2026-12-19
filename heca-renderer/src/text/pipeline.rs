//! **The graphics side of text**: the GPU setup, the vertex layout, clipping a draw to the screen,
//! and drawing a frame's queued text.

use cosmic_text::SwashCache;
use wgpu::util::DeviceExt;

use super::TextRenderer;
use super::geometry::Geometry;
use crate::composite::content_clip_stencil_state;
use crate::font;

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct TextVertex {
    pub(super) position: [f32; 2],
    pub(super) texcoord: [f32; 2],
    pub(super) color: [f32; 4],
    /// `0.0` = a normal glyph (occludes what is behind it); `1.0` = an additive
    /// halo tap (adds light, writes no alpha). Under premultiplied-alpha blending
    /// a fragment with `a == 0` and `rgb > 0` is exactly additive — the same trick
    /// `grid.wgsl` uses to let a rect's glow add light without occluding.
    pub(super) additive: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniforms {
    pub(super) screen_size: [f32; 2],
    pub(super) _pad: [f32; 2],
}

impl TextVertex {
    /// Where each field sits in a vertex, in the shader's locations: position, texcoord, color,
    /// additive.
    pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32];
}

/// What every text draw binds: the screen-size uniform, the glyph atlas and its sampler.
fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("text_bind_group_layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The one bind group bound for all text draws: the uniform, the shared glyph atlas, and a linear
/// sampler that clamps at the atlas edges.
fn atlas_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &wgpu::Buffer,
    atlas: &crate::atlas::Atlas,
) -> wgpu::BindGroup {
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("text_sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("text_atlas_bind_group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(atlas.view()),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

/// **The text pipeline**, plain or — given a stencil state — testing the rounded content-clip mask.
/// One definition for both, so the two cannot drift apart in anything but the stencil.
fn text_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    target_format: wgpu::TextureFormat,
    stencil: Option<wgpu::DepthStencilState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if stencil.is_some() {
            "text_stencil_pipeline"
        } else {
            "text_pipeline"
        }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<TextVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &TextVertex::ATTRIBUTES,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: stencil,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl TextRenderer {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("text_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../text.wgsl").into()),
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("text_uniforms"),
            contents: bytemuck::cast_slice(&[Uniforms {
                screen_size: [1.0, 1.0],
                _pad: [0.0; 2],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group_layout = bind_group_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("text_pipeline_layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = text_pipeline(device, &pipeline_layout, &shader, target_format, None);
        // Tests the rounded content-clip mask (`Equal` to ref 1, set per pass). Depth disabled.
        let stencil_pipeline = text_pipeline(
            device,
            &pipeline_layout,
            &shader,
            target_format,
            Some(content_clip_stencil_state()),
        );
        let atlas = crate::atlas::Atlas::new(device);
        let atlas_bind_group =
            atlas_bind_group(device, &bind_group_layout, &uniform_buffer, &atlas);

        Self {
            glow_alpha_scale: 0.0,
            font_system: font::embedded_font_system(),
            swash_cache: SwashCache::new(),
            pipeline,
            stencil_pipeline,
            geometry: Geometry::new(device),
            uniform_buffer,
            scale_factor: 1.0,
            screen_width: 1.0,
            target_size: None,
            current_clip: None,
            passes: 0,
            commands: Vec::new(),
            font_family: heca_grid_ui::font::DEFAULT_MONO_FAMILY.to_string(),
            icon_family: heca_grid_ui::font::ICON_FONT_FAMILY.to_string(),
            atlas,
            atlas_bind_group,
            label_cache: std::collections::HashMap::new(),
            run_layout_cache: std::collections::HashMap::new(),
            emit_cache: std::collections::HashMap::new(),
            frame: 0,
        }
    }

    pub fn set_screen_size(&mut self, queue: &wgpu::Queue, width: f32, height: f32) {
        self.screen_width = width;
        let uniforms = Uniforms {
            screen_size: [width, height],
            _pad: [0.0; 2],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[uniforms]));
    }

    pub fn render(
        &mut self,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
        stencil: Option<&wgpu::TextureView>,
    ) {
        if self.commands.is_empty() {
            return;
        }

        let (vertices, draws) = self.build_labels(queue);

        if vertices.is_empty() {
            self.commands.clear();
            return;
        }

        self.passes += 1;
        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("text_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: stencil.as_ref().map(|view| {
                wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: None,
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                }
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
        });

        rpass.set_pipeline(if stencil.is_some() {
            &self.stencil_pipeline
        } else {
            &self.pipeline
        });
        if stencil.is_some() {
            rpass.set_stencil_reference(1);
        }
        // One bind group for all text now: the shared glyph atlas.
        rpass.set_bind_group(0, &self.atlas_bind_group, &[]);
        let target_size = self.target_size.unwrap_or_else(|| {
            let texture = view.texture();
            [texture.width(), texture.height()]
        });
        self.geometry.draw(
            queue,
            &mut rpass,
            &vertices,
            &draws,
            self.scale_factor as f32,
            target_size,
        );
    }
}
