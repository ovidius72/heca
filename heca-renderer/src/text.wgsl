struct Uniforms {
    screen_size: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

@group(0) @binding(1)
var text_texture: texture_2d<f32>;
@group(0) @binding(2)
var text_sampler: sampler;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) texcoord: vec2<f32>,
    @location(2) color: vec4<f32>,
    // 0.0 = normal glyph, 1.0 = additive halo tap. See TextVertex::additive.
    @location(3) additive: f32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) texcoord: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) additive: f32,
    @location(3) @interpolate(flat) edges: vec4<f32>,
    @location(4) @interpolate(flat) widths: vec3<f32>,
    @location(5) screen_x: f32,
};

fn srgb_to_linear_channel(v: f32) -> f32 {
    if (v <= 0.04045) {
        return v / 12.92;
    }
    return pow((v + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_channel(rgb.r),
        srgb_to_linear_channel(rgb.g),
        srgb_to_linear_channel(rgb.b),
    );
}

fn project(in: VertexInput, edges: vec4<f32>) -> VertexOutput {
    var out: VertexOutput;
    let x = (in.position.x / uniforms.screen_size.x) * 2.0 - 1.0;
    let y = -((in.position.y / uniforms.screen_size.y) * 2.0 - 1.0);
    out.clip_position = vec4<f32>(x, y, 0.0, 1.0);
    out.texcoord = in.texcoord;
    out.color = in.color;
    out.additive = in.additive;
    out.edges = edges;
    out.screen_x = in.position.x / uniforms.screen_size.x;
    out.widths = vec3<f32>(0.0);
    return out;
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    return project(in, vec4<f32>(0.0));
}

@vertex
fn vs_mip(@location(0) pos_uv: vec4<f32>, @location(1) color: vec4<f32>,
          @location(2) params: vec4<f32>, @location(3) edges: vec4<f32>) -> VertexOutput {
    var out = project(VertexInput(pos_uv.xy, pos_uv.zw, color, params.x), edges);
    out.widths = params.yzw;
    return out;
}

fn shade(in: VertexOutput) -> vec4<f32> {
    // A glyph is white with its coverage as alpha, so the text's colour tints it; an emoji keeps its
    // own colours and its quad carries white (AtlasGlyph::own_colours).
    // The atlas has one level. Explicit LOD keeps sampling valid after discard.
    let texel = textureSampleLevel(text_texture, text_sampler, in.texcoord, 0.0);
    let a = in.color.a * texel.a;
    // Premultiplied-alpha blending is `dst = src.rgb + dst.rgb * (1 - src.a)`, so
    // emitting light with a zero alpha adds it without occluding anything behind —
    // which is what makes a halo tap read as glow rather than as a grey smear.
    let out_a = a * (1.0 - in.additive);
    return vec4<f32>(srgb_to_linear(in.color.rgb * texel.rgb) * a, out_a);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return shade(in);
}

// The fragment position is in physical pixels regardless of which mip the
// view selects. Evaluate the derivative before any divergent control flow.
@fragment
fn fs_mip(in: VertexOutput) -> @location(0) vec4<f32> {
    // A native level advances one texel per fragment. Adjacent mip widths
    // differ by at least a factor of two, leaving room for derivative error.
    let step_x = dpdx(in.screen_x);
    let native = abs(step_x * in.widths.xy - vec2<f32>(1.0)) < vec2<f32>(0.25);
    let selected = select(0.0, in.widths.x, native.x) + select(0.0, in.widths.y, native.y);
    if selected != in.widths.z {
        discard;
    }
    let p = in.clip_position.xy;
    if any(p < in.edges.xy) || any(p >= in.edges.zw) {
        discard;
    }
    return shade(in);
}
