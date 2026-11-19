// The cells. Every cell in view is one rectangle that covers it on the
// screen, and each pixel works out the rest for itself: where on the plane it
// looks through the lens (`lens.rs`'s `unproject`), how far inside its cell's
// outline that is and which way is in (`outline.rs`'s `near`), and from those
// the picture, the antialiased edge and the emboss. There is no mesh, so
// there is nothing for a rim to be faceted by.

struct Globals {
    // The window, in pixels.
    view: vec2<f32>,
    // Pixels per tile unit.
    scale: f32,
    // Lens strength.
    bow: f32,
    // Emboss strength, and its width as a share of the cell's depth.
    emboss: f32,
    width: f32,
    // The way the light travels across the window, y down.
    light: vec2<f32>,
    // How wide the easing of the lit slope is, as a share of the rim's depth.
    soft: f32,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var pictures: texture_2d_array<f32>;
@group(0) @binding(2) var picture_sampler: sampler;
// The tile's cells, a row each (`mesh.rs`'s `table`). Texel 0: the middle of
// the cell's box, one over its longer side, one over its depth. Then two
// texels a corner: its edge's outward normal, the edge's limit and the
// corner's arc's radius; the arc's centre and the next corner's arc's centre.
@group(0) @binding(3) var cells: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) offset: vec2<f32>,
    @location(1) @interpolate(flat) dim: f32,
    @location(2) @interpolate(flat) layer: i32,
    @location(3) @interpolate(flat) cell: vec2<u32>,
}

@vertex
fn vs_main(
    @builtin(vertex_index) index: u32,
    // Per instance: the rectangle that covers the cell, in window pixels (its
    // top-left and bottom-right corners); the tile's corner from the window's
    // corner (pan added); whether it's hovered; the picture's layer (-1 while
    // it loads); the cell's row and how many corners it has.
    @location(0) rect: vec4<f32>,
    @location(1) offset: vec2<f32>,
    @location(2) dim: f32,
    @location(3) layer: i32,
    @location(4) cell: vec2<u32>,
) -> VsOut {
    let at = mix(rect.xy, rect.zw, vec2<f32>(f32(index & 1u), f32(index >> 1u)));
    var out: VsOut;
    out.clip = vec4<f32>(at.x / globals.view.x * 2.0 - 1.0, 1.0 - at.y / globals.view.y * 2.0, 0.0, 1.0);
    out.offset = offset;
    out.dim = dim;
    out.layer = layer;
    out.cell = cell;
    return out;
}

struct Near {
    // How far inside the outline, in tile units.
    inside: f32,
    // The way in from the nearest part of the outline, and as the emboss
    // lights it.
    inward: vec2<f32>,
    slope: vec2<f32>,
    // How far inside as the emboss measures its rim: eased as the slope is.
    eased: f32,
}

fn along(normal: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(-normal.y, normal.x);
}

fn weight(inside: f32, soft: f32) -> f32 {
    return exp(-clamp(inside / soft, -30.0, 60.0));
}

fn behind(line: f32, arc: f32, soft: f32) -> f32 {
    return 1.0 - exp(-max(line - arc, 0.0) / soft);
}

// `outline.rs`'s `near`, line for line.
fn outline(row: i32, count: i32, p: vec2<f32>, soft_in: f32) -> Near {
    let soft = max(soft_in, 1e-3);
    var inside = 3.0e38;
    var inward = vec2<f32>(0.0);
    var plain = 3.0e38;
    var plain_inward = vec2<f32>(0.0);
    var sum = vec2<f32>(0.0);
    var total = 0.0;
    let last = textureLoad(cells, vec2<i32>(2 * count - 1, row), 0);
    var before = along(last.xy);
    var before_line = last.z - dot(p, last.xy);
    for (var i = 0; i < count; i++) {
        let edge = textureLoad(cells, vec2<i32>(1 + 2 * i, row), 0);
        let centres = textureLoad(cells, vec2<i32>(2 + 2 * i, row), 0);
        let normal = edge.xy;
        let run = along(normal);
        let rel = p - centres.xy;
        let line = edge.z - dot(p, normal);
        if line < plain {
            plain = line;
            plain_inward = -normal;
        }
        let heavy = weight(line, soft);
        sum += -normal * heavy;
        total += heavy;
        if dot(rel, run) >= 0.0 {
            // Past this corner's arc: the edge's, if short of the next one's.
            if dot(p - centres.zw, run) <= 0.0 && line < inside {
                inside = line;
                inward = -normal;
            }
        } else if dot(rel, before) > 0.0 {
            // Between the two edges' ends: the arc's.
            let far = length(rel);
            var to_centre = vec2<f32>(0.0);
            if far > 1e-6 {
                to_centre = -rel / far;
            }
            let arc = edge.w - far;
            let arc_heavy = weight(arc, soft) * behind(before_line, arc, soft) * behind(line, arc, soft);
            sum += to_centre * arc_heavy;
            total += arc_heavy;
            if arc < inside {
                inside = arc;
                inward = to_centre;
            }
        }
        before = run;
        before_line = line;
    }
    if inside == 3.0e38 {
        inside = plain;
        inward = plain_inward;
    }
    var found: Near;
    found.inside = inside;
    found.inward = inward;
    found.slope = sum / total;
    found.eased = -soft * log(total);
    return found;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // The lens, backwards. A plane point c pixels from the window's centre
    // is drawn at c / k, k = 1 + beta |c|^2; so this pixel, s from the
    // centre, shows the plane at s k, with k the root of that nearer 1.
    let s = in.clip.xy - globals.view * 0.5;
    let beta = globals.bow * 0.5 / (dot(globals.view, globals.view) * 0.25);
    let root = 1.0 - 4.0 * beta * dot(s, s);
    if root < 0.0 {
        // Outside the disc a lens that shrinks this much brings the whole
        // plane into: nothing is there.
        discard;
    }
    let k = 2.0 / (1.0 + sqrt(root));
    let c = s * k;
    let p = (c + globals.view * 0.5) / globals.scale - in.offset;

    let row = i32(in.cell.x);
    let head = textureLoad(cells, vec2<i32>(0, row), 0);
    let depth = 1.0 / head.w;
    let found = outline(row, i32(in.cell.y), p, globals.soft * globals.width * depth);

    // A step on the plane is not the same step in the window: the lens
    // stretches the plane by 1 / k across the line to the centre and by
    // (2 - k) / k^2 along it. `squeeze` is the term that turns a slope on
    // the plane into the slope the window sees (times k).
    let squeeze = 2.0 * beta / max(2.0 - k, 0.05);
    let seen = found.inward + squeeze * c * dot(c, found.inward);
    // The edge, antialiased: how far inside the outline, in window pixels.
    let pixels = found.inside * globals.scale / (k * max(length(seen), 1e-6));
    let cover = clamp(pixels + 0.5, 0.0, 1.0);
    if cover <= 0.0 {
        discard;
    }

    var color = vec3<f32>(0.17, 0.17, 0.18);
    if in.layer >= 0 {
        let uv = (p - head.xy) * head.z + vec2<f32>(0.5);
        color = textureSampleLevel(pictures, picture_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), in.layer, 0.0).rgb;
    }

    // The emboss: near the rim the colour is sunk a little, then lit or
    // shaded by which way the slope there faces the light, in the window.
    if globals.emboss > 0.0 {
        let rim = 1.0 - smoothstep(0.0, globals.width, found.eased * head.w);
        let steep = length(found.slope);
        let lit_slope = found.slope + squeeze * c * dot(c, found.slope);
        let lit_long = length(lit_slope);
        var inward = vec2<f32>(0.0);
        if lit_long > 1e-6 {
            // One long, but fading out where opposite slopes meet.
            inward = lit_slope / lit_long * min(steep * 2.0, 1.0);
        }
        let lit = dot(inward, normalize(globals.light));
        let shade = (-0.35 + lit) * rim * globals.emboss;
        color = clamp(color + vec3<f32>(shade), vec3<f32>(0.0), vec3<f32>(1.0));
    }

    // The hovered cell, dimmed over the emboss so it's even across the cell.
    color = mix(color, vec3<f32>(0.0), in.dim * 0.4);
    // Where a shrinking lens turns the plane edge-on, at the rim of its
    // disc, the cells fade out rather than crush into noise.
    let limb = smoothstep(0.0, 0.3, 2.0 - k);
    // Cells never overlap, so each adds its share of a pixel to the black
    // behind: two cells' edges in one pixel sum, with no seam.
    return vec4<f32>(color * cover * limb, 1.0);
}
