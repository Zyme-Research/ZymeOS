// Port of three.js r169 MeshStandardMaterial as the level uses it:
// metalness 0, roughness 1 x map, colour / normal / roughness / AO maps,
// lit by one hemisphere, one ambient and one shadowless directional light,
// plus the ceiling panels' fake bounce (bounce.wgsl, prepended by the
// renderer). No tone mapping; sRGB output.

struct Globals {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // Light colours are linear and already multiplied by intensity.
    sky: vec4<f32>,
    ground: vec4<f32>,
    ambient: vec4<f32>,
    // Unit vector from a surface toward the directional light.
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    // x: 1 = encode sRGB in the shader (plain target), 0 = target encodes.
    params: vec4<f32>,
}

struct Material {
    // x: normalScale, y: aoMapIntensity.
    params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var map_sampler: sampler;
@group(1) @binding(2) var color_map: texture_2d<f32>;
@group(1) @binding(3) var normal_map: texture_2d<f32>;
@group(1) @binding(4) var roughness_map: texture_2d<f32>;
@group(1) @binding(5) var ao_map: texture_2d<f32>;

const PI: f32 = 3.141592653589793;
const RECIPROCAL_PI: f32 = 0.3183098861837907;
const EPSILON: f32 = 1e-6;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec3<f32>,
    @location(4) bitangent: vec3<f32>,
    // The panels' bounce, 0..1, interpolated from the vertices.
    @location(5) bounce: f32,
}

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec3<f32>,
    @location(4) bitangent: vec3<f32>,
    // The panels' bounce, 0..1, worked out once on the CPU with the same
    // falloff (mesh.rs, lighting.rs `bounce_strength`): the level and its
    // panels never move, and the walls are cut into 2 m rows for it.
    @location(11) bounce: f32,
) -> VsOut {
    var out: VsOut;
    out.clip = globals.view_proj * vec4<f32>(position, 1.0);
    out.world = position;
    out.normal = normal;
    out.uv = uv;
    out.tangent = tangent;
    out.bitangent = bitangent;
    out.bounce = bounce;
    return out;
}

fn pow2(x: f32) -> f32 {
    return x * x;
}

// three: F_Schlick with the Spherical Gaussian approximation.
fn f_schlick(f0: vec3<f32>, f90: f32, dot_vh: f32) -> vec3<f32> {
    let fresnel = exp2((-5.55473 * dot_vh - 6.98316) * dot_vh);
    return f0 * (1.0 - fresnel) + vec3<f32>(f90 * fresnel);
}

// three: V_GGX_SmithCorrelated.
fn v_ggx_smith_correlated(alpha: f32, dot_nl: f32, dot_nv: f32) -> f32 {
    let a2 = pow2(alpha);
    let gv = dot_nl * sqrt(a2 + (1.0 - a2) * pow2(dot_nv));
    let gl = dot_nv * sqrt(a2 + (1.0 - a2) * pow2(dot_nl));
    return 0.5 / max(gv + gl, EPSILON);
}

// three: D_GGX.
fn d_ggx(alpha: f32, dot_nh: f32) -> f32 {
    let a2 = pow2(alpha);
    let denom = pow2(dot_nh) * (a2 - 1.0) + 1.0;
    return RECIPROCAL_PI * a2 / pow2(denom);
}

// three: BRDF_GGX.
fn brdf_ggx(l: vec3<f32>, v: vec3<f32>, n: vec3<f32>, f0: vec3<f32>, f90: f32, roughness: f32) -> vec3<f32> {
    let alpha = pow2(roughness);
    let h = normalize(l + v);
    let dot_nl = saturate(dot(n, l));
    let dot_nv = saturate(dot(n, v));
    let dot_nh = saturate(dot(n, h));
    let dot_vh = saturate(dot(v, h));
    let f = f_schlick(f0, f90, dot_vh);
    let vis = v_ggx_smith_correlated(alpha, dot_nl, dot_nv);
    let d = d_ggx(alpha, dot_nh);
    return f * (vis * d);
}

// three: sRGBTransferOETF.
fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let hi = pow(c, vec3<f32>(0.41666)) * 1.055 - vec3<f32>(0.055);
    let lo = c * 12.92;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // three textures are flipY: v = 0 is the bottom row of the image.
    let uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);

    let diffuse_color = textureSample(color_map, map_sampler, uv).rgb;
    let roughness_factor = textureSample(roughness_map, map_sampler, uv).g;
    let map_n = textureSample(normal_map, map_sampler, uv).xyz * 2.0 - vec3<f32>(1.0);
    let ao_texel = textureSample(ao_map, map_sampler, uv).r;

    // normal_fragment_maps: tangent-space normal map through the frame
    // getTangentFrame derives (T and B along +U and +V, unit length here).
    let n_geo = normalize(in.normal);
    let scaled = vec3<f32>(map_n.xy * material.params.x, map_n.z);
    let n = normalize(in.tangent * scaled.x + in.bitangent * scaled.y + n_geo * scaled.z);

    // lights_physical_fragment: metalness 0, so F0 = 0.04 and F90 = 1. The
    // geometric-roughness term is zero on flat faces.
    let roughness = min(max(roughness_factor, 0.0525), 1.0);
    let f0 = vec3<f32>(0.04);

    let v = normalize(globals.camera_pos.xyz - in.world);

    // RE_Direct_Physical for the directional light.
    let l = globals.sun_dir.xyz;
    let direct_irradiance = saturate(dot(n, l)) * globals.sun_color.rgb;
    let direct_diffuse = direct_irradiance * diffuse_color * RECIPROCAL_PI;
    let direct_specular = direct_irradiance * brdf_ggx(l, v, n, f0, 1.0, roughness);

    // Ambient + hemisphere irradiance, RE_IndirectDiffuse_Physical. With no
    // environment map the indirect specular term is zero.
    let hemi_weight = 0.5 * dot(n, vec3<f32>(0.0, 1.0, 0.0)) + 0.5;
    // The bounce adds to it, more towards the panels ([533]).
    let bounce = panels.color.rgb * in.bounce;
    let irradiance = globals.ambient.rgb + bounce
        + mix(globals.ground.rgb, globals.sky.rgb, hemi_weight);
    var indirect_diffuse = irradiance * diffuse_color * RECIPROCAL_PI;

    // aomap_fragment: occlusion scales indirect diffuse only.
    let ambient_occlusion = (ao_texel - 1.0) * material.params.y + 1.0;
    indirect_diffuse *= ambient_occlusion;

    var outgoing = direct_diffuse + indirect_diffuse + direct_specular;
    if globals.params.x > 0.5 {
        outgoing = linear_to_srgb(outgoing);
    }
    return vec4<f32>(outgoing, 1.0);
}
