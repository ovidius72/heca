use super::{TextBox, TextRenderer, TextStyle};

const CELL_WIDTH: f32 = 9.1;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn render_scene(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut TextRenderer,
    width: u32,
    mip: Option<u32>,
    scene: impl FnOnce(&mut TextRenderer),
) -> Vec<u8> {
    let level = mip.unwrap_or(0);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("text projection"),
        size: wgpu::Extent3d {
            width: width << level,
            height: 64 << level,
            depth_or_array_layers: 1,
        },
        mip_level_count: if mip.is_some() { 2 } else { 1 },
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.begin_frame();
    scene(renderer);
    renderer.render(queue, &view, &mut encoder, None);
    queue.submit([encoder.finish()]);
    crate::gpu::rgba8_mip_pixels(device, queue, &texture, level)
}

fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut TextRenderer,
    width: u32,
    mip: Option<u32>,
) -> Vec<u8> {
    render_scene(device, queue, renderer, width, mip, |renderer| {
        renderer.set_clip(None);
        renderer.queue_terminal_run(
            "rrrrr",
            TextBox {
                x: 0.,
                y: 0.,
                w: 5. * CELL_WIDTH,
                h: 24.,
            },
            15.,
            TextStyle {
                color: [1.; 4],
                bold: false,
                italic: false,
                faux_italic: false,
                font_family: Some("Maple Mono Normal NF"),
            },
            CELL_WIDTH,
            &[0, 1, 2, 3, 4],
            &[[1.; 4]; 5],
            true,
        );
        renderer.set_clip(Some([0., 24., 16.25, 24.]));
        renderer.queue_text("████", 0., 24., 16., [1.; 4]);
        renderer.set_clip(None);
        renderer.queue_text("B", 32., 24., 16., [1.; 4]);
    })
}

#[test]
fn a_label_outside_the_logical_clip_can_project_inside_the_mip_scissor() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut renderer = TextRenderer::new(&device, FORMAT);
    renderer.set_screen_size(&queue, 64., 64.);
    for mip in [Some(1), None] {
        let mut draw = |clip| {
            render_scene(&device, &queue, &mut renderer, 32, mip, |renderer| {
                renderer.set_clip(clip);
                renderer.queue_text("██", 12., 12., 16., [1.; 4]);
            })
        };
        let reference = draw(None);
        let clipped = draw(Some([0., 0., 8., 64.]));
        assert!(
            reference
                .as_chunks::<128>()
                .0
                .iter()
                .any(|row| row[6 * 4..8 * 4].iter().any(|&v| v != 0))
        );
        assert_left_clip::<128>(&clipped, &reference, 8);
        assert!(draw(Some([6.25, 0., 0., 64.])).iter().all(|&v| v == 0));
    }
}

#[test]
fn implicit_projection_follows_each_attachment_even_with_cached_runs() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut implicit = TextRenderer::new(&device, FORMAT);
    let mut explicit = TextRenderer::new(&device, FORMAT);
    for renderer in [&mut implicit, &mut explicit] {
        renderer.set_screen_size(&queue, 50.5, 51.2);
        renderer.set_scale_factor(1.25);
    }
    for width in [63, 64, 63] {
        explicit.set_target_size(width, 64);
        let reference = render(&device, &queue, &mut explicit, width, None);
        assert!(reference[..width as usize * 24 * 4].iter().any(|&v| v != 0));
        assert!(
            reference == render(&device, &queue, &mut implicit, width, None),
            "width {width}"
        );
    }
}

#[test]
fn implicit_mip_view_preserves_clipped_and_unclipped_text() {
    let Some((device, queue)) = crate::gpu::headless_with_limits(wgpu::Limits {
        max_vertex_buffers: 1,
        ..Default::default()
    }) else {
        return;
    };
    let mut renderer = TextRenderer::new(&device, FORMAT);
    renderer.geometry = super::geometry::Geometry::with_budget(&device, 256);
    renderer.set_screen_size(&queue, 64., 64.);
    let reference = render(&device, &queue, &mut renderer, 64, None);
    let rows = reference.as_chunks::<256>().0;
    for columns in [16..17, 32..64] {
        assert!(rows[24..].iter().any(|row| {
            row[columns.start * 4..columns.end * 4]
                .iter()
                .any(|&v| v != 0)
        }));
    }
    assert!(
        rows[24..]
            .iter()
            .all(|row| row[17 * 4..32 * 4].iter().all(|&v| v == 0))
    );
    for level in [0, 1] {
        assert!(
            reference == render(&device, &queue, &mut renderer, 64, Some(level)),
            "mip {level}"
        );
    }
}

#[test]
fn mip_clip_uses_physical_pixels_even_when_projection_differs_from_display_scale() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut renderer = TextRenderer::new(&device, FORMAT);
    renderer.set_screen_size(&queue, 64., 51.2);
    renderer.set_scale_factor(1.25);
    let reference = render(&device, &queue, &mut renderer, 82, None);
    // Compare the clipped label, separately from terminal pixel snapping.
    let start = 30 * 82 * 4;
    assert!(
        reference[start..]
            .as_chunks::<{ 82 * 4 }>()
            .0
            .iter()
            .any(|row| row[20 * 4 + 3] != 0)
    );
    for level in [0, 1] {
        let pixels = render(&device, &queue, &mut renderer, 82, Some(level));
        assert!(reference[start..] == pixels[start..], "mip {level}");
    }
}

#[test]
fn scaled_mips_match_known_targets_after_a_native_run() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut implicit = TextRenderer::new(&device, FORMAT);
    let mut explicit = TextRenderer::new(&device, FORMAT);
    for renderer in [&mut implicit, &mut explicit] {
        renderer.set_screen_size(&queue, 64., 64.);
    }
    for (width, level) in [
        (64, 0),
        (128, 0),
        (32, 1),
        (128, 1),
        (13, 0),
        (96, 0),
        (64, 1),
    ] {
        explicit.set_target_size(width, 64);
        let reference = render(&device, &queue, &mut explicit, width, Some(level));
        let actual = render(&device, &queue, &mut implicit, width, Some(level));
        assert!(reference == actual, "width {width}, mip {level}");
    }
}

#[test]
fn scaling_the_attachment_preserves_logical_terminal_glyph_geometry() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut renderer = TextRenderer::new(&device, FORMAT);
    renderer.set_screen_size(&queue, 64., 64.);
    let widths = [64, 13, 128].map(|width| {
        renderer.emit_cache.clear();
        render(&device, &queue, &mut renderer, width, None);
        let run = renderer
            .emit_cache
            .iter()
            .find(|(k, _)| k.start_col.is_some())
            .unwrap()
            .1;
        let first = run.verts[0].position[0];
        let advance = run.verts[4].position[0] - first;
        let expected = if width == 64 {
            CELL_WIDTH.round()
        } else {
            CELL_WIDTH
        };
        assert!(
            (advance - expected).abs() < 0.0001,
            "width {width}, advance {advance}"
        );
        run.verts[1].position[0] - first
    });
    assert!(widths[0] > 0.);
    assert_eq!(widths, [widths[0]; 3]);
}

#[test]
fn label_outside_every_possible_mip_is_culled_before_opening_a_pass() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut renderer = TextRenderer::new(&device, FORMAT);
    renderer.set_screen_size(&queue, 64., 64.);
    let pixels = render_scene(&device, &queue, &mut renderer, 32, Some(1), |renderer| {
        renderer.set_clip(Some([0., 0., 8., 64.]));
        renderer.queue_text("██", 40., 12., 16., [1.; 4]);
    });
    assert!(pixels.iter().all(|&v| v == 0));
    assert_eq!(renderer.passes(), 0);
}

#[test]
fn clipping_preserves_the_rounded_edge_of_a_fractional_halo() {
    let (device, queue) = crate::gpu::headless_device_or_skip!();
    let mut renderer = TextRenderer::new(&device, FORMAT);
    renderer.set_screen_size(&queue, 64., 64.);
    let mut draw = |clip| {
        render_scene(&device, &queue, &mut renderer, 64, Some(1), |renderer| {
            renderer.set_clip(clip);
            renderer.queue_text_in_box(
                "█",
                10.4,
                0.,
                32.,
                32.,
                16.,
                [1.; 4],
                Default::default(),
                heca_grid_ui::scene::TextAlign::Start,
                false,
                None,
                Some(super::TextGlow {
                    radius: 2.25,
                    color: [1.; 4],
                    intensity: 1.,
                }),
            );
        })
    };
    let reference = draw(None);
    let clipped = draw(Some([0., 0., 8., 64.]));
    assert!(
        reference
            .as_chunks::<256>()
            .0
            .iter()
            .any(|row| row[7 * 4] != 0),
        "the halo must reach column 7"
    );
    assert_left_clip::<256>(&clipped, &reference, 8);
}

fn assert_left_clip<const STRIDE: usize>(clipped: &[u8], reference: &[u8], width: usize) {
    let edge = width * 4;
    for (row, expected) in clipped
        .as_chunks::<STRIDE>()
        .0
        .iter()
        .zip(reference.as_chunks::<STRIDE>().0)
    {
        assert_eq!(&row[..edge], &expected[..edge]);
        assert!(row[edge..].iter().all(|&v| v == 0));
    }
}
