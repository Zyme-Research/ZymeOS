// Port of three.js MeshBasicMaterial: texel x colour, no lighting. Used for
// the canvases (picture and weave), the emissive ceiling panels and the
// placement ghost. One instance per draw item: a model matrix, a tint and how
// much the panels' bounce shades it (canvases 1, panels and ghost 0). The
// bounce is taken per vertex (bounce.wgsl, prepended by the renderer): a
// canvas is small beside the falloff.

struct Globals {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sky: vec4<f32>,
    ground: vec4<f32>,
    ambient: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var map_sampler: sampler;
@group(1) @binding(1) var color_map: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
}

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(5) model_0: vec4<f32>,
    @location(6) model_1: vec4<f32>,
    @location(7) model_2: vec4<f32>,
    @location(8) model_3: vec4<f32>,
    @location(9) tint: vec4<f32>,
    @location(10) shade: vec4<f32>,
    @location(1) normal: vec3<f32>,
) -> VsOut {
    let model = mat4x4<f32>(model_0, model_1, model_2, model_3);
    let world = model * vec4<f32>(position, 1.0);
    var out: VsOut;
    out.clip = globals.view_proj * world;
    out.uv = uv;
    out.tint = tint;
    // A canvas: a picture under a panel a little brighter than one between
    // panels, never brighter than drawn unlit. The panels and the ghost skip
    // the loop.
    if shade.x > 0.5 {
        let n = normalize((model * vec4<f32>(normal, 0.0)).xyz);
        let t = saturate(bounce_strength(world.xyz, n) * panels.picture.y);
        out.tint = vec4<f32>(tint.rgb * mix(panels.picture.x, 1.0, t), tint.a);
    }
    return out;
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let hi = pow(c, vec3<f32>(0.41666)) * 1.055 - vec3<f32>(0.055);
    let lo = c * 12.92;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    var color = textureSample(color_map, map_sampler, uv).rgb * in.tint.rgb;
    if globals.params.x > 0.5 {
        color = linear_to_srgb(color);
    }
    return vec4<f32>(color, in.tint.a);
}
