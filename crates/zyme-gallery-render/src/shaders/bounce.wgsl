// The ceiling panels' fake bounce ([533]): no shadows, no baking, just a
// falloff towards the panels' rectangles. unlit.wgsl works it out per
// vertex for the canvases, which move; level.wgsl reads the bounce colour
// here and the strength from its vertices, worked out once on the CPU with
// the same falloff, since the level never moves.
// `lighting.rs` builds the uniform (`panel_uniform`) and mirrors this
// arithmetic (`bounce_strength`, `picture_shade`) for its tests.

const MAX_PANELS: u32 = 128u;

struct Panels {
    // x: panels in use, y: 1 / r², z: knee, w: cosine wrap.
    params: vec4<f32>,
    // Bounce colour times intensity (linear).
    color: vec4<f32>,
    // x: a picture's brightness with no bounce, y: how fast it rises.
    picture: vec4<f32>,
    // Each panel's centre (xyz).
    centers: array<vec4<f32>, MAX_PANELS>,
    // Each panel's half rectangle (x, z), already inset.
    halves: array<vec4<f32>, MAX_PANELS>,
}

@group(0) @binding(1) var<uniform> panels: Panels;

// How much of the bounce reaches `p` on a surface facing `n`, 0..1.
fn bounce_strength(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var dir = vec3<f32>(0.0);
    var sum = 0.0;
    let count = min(u32(panels.params.x), MAX_PANELS);
    for (var i = 0u; i < count; i++) {
        let c = panels.centers[i].xyz;
        let h = panels.halves[i].xy;
        // Nearest point of the panel's rectangle.
        let q = clamp(p.xz, c.xz - h, c.xz + h);
        let v = vec3<f32>(q.x - p.x, c.y - p.y, q.y - p.z);
        let g = 1.0 / (1.0 + dot(v, v) * panels.params.y);
        let f = g * g;
        dir += v * f;
        sum += f;
    }
    // One wrapped cosine against the weighted direction to the panels.
    let cosine = dot(n, dir) / max(length(dir), 1e-4);
    let wrap = panels.params.w;
    let e = sum * saturate((cosine + wrap) / (1.0 + wrap));
    return e / (e + panels.params.z);
}
