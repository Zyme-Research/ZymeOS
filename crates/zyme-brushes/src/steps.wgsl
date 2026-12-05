// One compute entry point per recipe step. A mask is an array of f32 in 0..1,
// row by row: `src` is the running mask, `aux` a second one (combine), and
// each pass writes a fresh `dst`.

struct Params {
    width: u32,
    height: u32,
    seed: u32,
    mode: u32,
    p0: f32,
    p1: f32,
    p2: f32,
    p3: f32,
}

@group(0) @binding(0) var<uniform> u: Params;
@group(0) @binding(1) var<storage, read> src: array<f32>;
@group(0) @binding(2) var<storage, read> aux: array<f32>;
@group(0) @binding(3) var<storage, read_write> dst: array<f32>;

const TAU: f32 = 6.28318530718;

fn inside(id: vec3<u32>) -> bool {
    return id.x < u.width && id.y < u.height;
}

fn index(x: u32, y: u32) -> u32 {
    return y * u.width + x;
}

// The running mask at a pixel, clamped to the edge.
fn at(x: i32, y: i32) -> f32 {
    let cx = u32(clamp(x, 0, i32(u.width) - 1));
    let cy = u32(clamp(y, 0, i32(u.height) - 1));
    return src[index(cx, cy)];
}

// The running mask between pixels, bilinear.
fn sample(p: vec2<f32>) -> f32 {
    let base = floor(p - 0.5);
    let t = p - 0.5 - base;
    let x = i32(base.x);
    let y = i32(base.y);
    let top = mix(at(x, y), at(x + 1, y), t.x);
    let bottom = mix(at(x, y + 1), at(x + 1, y + 1), t.x);
    return mix(top, bottom, t.y);
}

// PCG hash: well-distributed 32 bits from 32 bits.
fn hash(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    return f32(hash(bitcast<u32>(x) ^ hash(bitcast<u32>(y) ^ hash(seed)))) / 4294967295.0;
}

fn fade(t: vec2<f32>) -> vec2<f32> {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

// Value noise in 0..1.
fn value_noise(p: vec2<f32>, seed: u32) -> f32 {
    let cell = floor(p);
    let x = i32(cell.x);
    let y = i32(cell.y);
    let t = fade(p - cell);
    let top = mix(lattice(x, y, seed), lattice(x + 1, y, seed), t.x);
    let bottom = mix(lattice(x, y + 1, seed), lattice(x + 1, y + 1, seed), t.x);
    return mix(top, bottom, t.y);
}

fn gradient(x: i32, y: i32, seed: u32, d: vec2<f32>) -> f32 {
    let angle = lattice(x, y, seed) * TAU;
    return dot(vec2<f32>(cos(angle), sin(angle)), d);
}

// Perlin (gradient) noise, mapped from about ±0.71 to 0..1.
fn perlin_noise(p: vec2<f32>, seed: u32) -> f32 {
    let cell = floor(p);
    let x = i32(cell.x);
    let y = i32(cell.y);
    let f = p - cell;
    let t = fade(f);
    let top = mix(gradient(x, y, seed, f), gradient(x + 1, y, seed, f - vec2(1.0, 0.0)), t.x);
    let bottom = mix(gradient(x, y + 1, seed, f - vec2(0.0, 1.0)), gradient(x + 1, y + 1, seed, f - vec2(1.0, 1.0)), t.x);
    return clamp(mix(top, bottom, t.y) * 0.7071 + 0.5, 0.0, 1.0);
}

// fBm: octaves of noise, each twice the frequency and half the weight.
// mode 0 = value, 1 = perlin.
fn fbm(p: vec2<f32>, kind: u32, octaves: u32, seed: u32) -> f32 {
    var sum = 0.0;
    var weight = 1.0;
    var total = 0.0;
    var frequency = 1.0;
    for (var i = 0u; i < max(octaves, 1u); i++) {
        let q = p * frequency;
        let s = hash(seed + i);
        let n = select(value_noise(q, s), perlin_noise(q, s), kind == 1u);
        sum += n * weight;
        total += weight;
        weight *= 0.5;
        frequency *= 2.0;
    }
    return sum / total;
}

fn pixel(id: vec3<u32>) -> vec2<f32> {
    return vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5);
}

// p0 scale (px per cell), p1 octaves, mode noise kind.
@compute @workgroup_size(8, 8)
fn noise(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let p = pixel(id) / max(u.p0, 1.0);
    dst[index(id.x, id.y)] = fbm(p, u.mode, u32(u.p1), u.seed);
}

// p0 size (diameter / mask), p1 aspect, p2 falloff (0 hard, 1 soft to the centre).
@compute @workgroup_size(8, 8)
fn shape(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let size = vec2<f32>(f32(u.width), f32(u.height));
    let radius = 0.5 * u.p0 * min(size.x, size.y) * vec2<f32>(max(u.p1, 0.01), 1.0);
    let d = length((pixel(id) - size * 0.5) / max(radius, vec2(0.5)));
    let edge = clamp(u.p2, 0.0, 1.0);
    let v = select(1.0 - smoothstep(1.0 - edge, 1.0, d), select(1.0, 0.0, d > 1.0), edge < 0.001);
    dst[index(id.x, id.y)] = v;
}

// p0 black point, p1 white point, p2 gamma.
@compute @workgroup_size(8, 8)
fn levels(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let i = index(id.x, id.y);
    let span = max(u.p1 - u.p0, 0.0001);
    dst[i] = pow(clamp((src[i] - u.p0) / span, 0.0, 1.0), 1.0 / max(u.p2, 0.01));
}

// p0 level, p1 softness (width of the ramp around the level).
@compute @workgroup_size(8, 8)
fn threshold(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let i = index(id.x, id.y);
    let half = max(u.p1, 0.0) * 0.5;
    dst[i] = select(smoothstep(u.p0 - half, u.p0 + half, src[i]), step(u.p0, src[i]), half < 0.0005);
}

// A gaussian along one axis: mode 0 = x, 1 = y. p0 radius (px), about 2.5 sigma.
@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let reach = i32(ceil(u.p0));
    let sigma = max(u.p0 / 2.5, 0.0001);
    let axis = select(vec2<i32>(1, 0), vec2<i32>(0, 1), u.mode == 1u);
    var sum = 0.0;
    var total = 0.0;
    for (var k = -reach; k <= reach; k++) {
        let w = exp(-f32(k * k) / (2.0 * sigma * sigma));
        let o = axis * k;
        sum += at(i32(id.x) + o.x, i32(id.y) + o.y) * w;
        total += w;
    }
    dst[index(id.x, id.y)] = sum / total;
}

@compute @workgroup_size(8, 8)
fn invert(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let i = index(id.x, id.y);
    dst[i] = 1.0 - src[i];
}

// Moves pixels along two perlin fields. p0 amount (px), p1 scale (px per cell).
@compute @workgroup_size(8, 8)
fn warp(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let p = pixel(id);
    let q = p / max(u.p1, 1.0);
    let offset = vec2<f32>(fbm(q, 1u, 2u, u.seed), fbm(q, 1u, 2u, hash(u.seed ^ 0x9e3779b9u))) * 2.0 - 1.0;
    dst[index(id.x, id.y)] = sample(p + offset * u.p0);
}

// Merges `aux` into the running mask. mode 0 multiply, 1 screen, 2 min, 3 max.
@compute @workgroup_size(8, 8)
fn combine(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let i = index(id.x, id.y);
    let a = src[i];
    let b = aux[i];
    var v = a * b;
    switch u.mode {
        case 1u: { v = 1.0 - (1.0 - a) * (1.0 - b); }
        case 2u: { v = min(a, b); }
        case 3u: { v = max(a, b); }
        default: {}
    }
    dst[i] = v;
}

// An uploaded image into a pass's own buffer.
@compute @workgroup_size(8, 8)
fn copy(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let i = index(id.x, id.y);
    dst[i] = src[i];
}

// Fades the running mask to black towards its edges, inside the ellipse the
// mask's rectangle holds. p0 how far in the fade starts (0 = off, 1 = from
// the centre).
@compute @workgroup_size(8, 8)
fn vignette(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) { return; }
    let size = vec2<f32>(f32(u.width), f32(u.height));
    // One pixel in from the border, so the outermost pixels are fully black.
    let d = length((pixel(id) - size * 0.5) / max(size * 0.5 - 1.0, vec2(1.0)));
    let i = index(id.x, id.y);
    dst[i] = src[i] * (1.0 - smoothstep(1.0 - clamp(u.p0, 0.0, 1.0), 1.0, d));
}
