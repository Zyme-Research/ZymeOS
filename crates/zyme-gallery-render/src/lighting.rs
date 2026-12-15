//! The light rig, ported from `src/lighting.js`: a hemisphere, an ambient and
//! one shadowless directional light, plus the ceiling panels' fake bounce
//! ([533]). No spot lights, no shadow maps, no baking. All of it is static.

use gallery_core::level::CeilingPanel;
use glam::{Vec2, Vec3};

use crate::srgb_to_linear;

/// Fill tint: near-white, faintly warm (`FILL`).
pub const FILL: u32 = 0xff_fd_f8;
/// Hemisphere ground term, the bounce off the wood floor (`GROUND_BOUNCE`).
pub const GROUND_BOUNCE: u32 = 0xd9_d2_c8;
pub const HEMI_INTENSITY: f32 = 1.55;
/// The flat fill. It was 1.43 before the bounce ([533]); the bounce took
/// [`AMBIENT_GIVEN_TO_BOUNCE`] of it and hands it back unevenly, more near the
/// panels and less in the corners.
pub const AMBIENT_INTENSITY: f32 = 1.43 - AMBIENT_GIVEN_TO_BOUNCE;
/// The part of the old ambient the bounce replaces.
pub const AMBIENT_GIVEN_TO_BOUNCE: f32 = 0.7;
pub const SUN_COLOR: u32 = 0xff_fa_f0;
pub const SUN_INTENSITY: f32 = 1.4;
/// The directional light's position; its target is the origin, so the light
/// direction is simply this, normalised.
pub const SUN_POSITION: Vec3 = Vec3::new(11.0, 14.0, 9.0);
/// Ceiling panel colour: emissive, drawn at full strength with no lighting,
/// so it is the brightest thing in the room.
pub const PANEL_COLOR: u32 = 0xff_fd_f5;

/// Panels the bounce uniform has room for. The room has 48 and the skylit
/// hall's lantern 98 panes ([532]), so it was raised from 64; the array is a
/// fixed size so the uniform never changes shape, and panels past it are
/// left out of the bounce (they are still drawn).
pub const MAX_PANELS: usize = 128;
/// The falloff's radius (m): a panel's share is `(1 / (1 + d² / r²))²` at
/// distance `d` from its rectangle, a quarter at `r`. Squared so the nearest
/// panels dominate the sum and the room darkens towards its corners.
pub const BOUNCE_RADIUS: f32 = 3.0;
/// The bounce's most irradiance (times [`FILL`]), approached and never
/// reached: `BOUNCE_INTENSITY · e / (e + BOUNCE_KNEE)` of the panels' summed
/// falloff `e`.
pub const BOUNCE_INTENSITY: f32 = 1.3;
/// Where the bounce reaches half its most.
pub const BOUNCE_KNEE: f32 = 0.5;
/// Wrap of the bounce's cosine: a surface facing sideways to the panels
/// still takes `WRAP / (1 + WRAP)` of it, as bounced light would.
pub const BOUNCE_WRAP: f32 = 1.0;
/// A hung picture's brightness where the bounce is nil; it rises to 1 (as
/// drawn before the bounce, never brighter, so colours never wash out) at a
/// bounce strength of `1 / PICTURE_SHADE_GAIN`.
pub const PICTURE_SHADE_MIN: f32 = 0.85;
/// How fast a picture's brightness rises with the bounce: full at a strength
/// of a third, about what a picture under a panel at eye height takes.
pub const PICTURE_SHADE_GAIN: f32 = 3.0;

/// How far in from each edge of a panel the bounce's falloff is measured
/// from (m): a 3.3 m room panel acts as its middle 0.3 m, so a picture under
/// a panel takes more than one between two, while a long lantern stays a long
/// rectangle.
pub const BOUNCE_CORE_INSET: f32 = 1.5;

/// A panel's rectangle as the falloff measures from it.
fn bounce_half(panel: &CeilingPanel) -> Vec2 {
    (panel.half - Vec2::splat(BOUNCE_CORE_INSET)).max(Vec2::ZERO)
}

/// The bounce uniform's header, then the centres and the half footprints,
/// in `vec4`s (`level.wgsl`'s and `unlit.wgsl`'s `Panels`).
pub const PANEL_UNIFORM_VEC4S: usize = PANEL_HEADER + 2 * MAX_PANELS;
/// `vec4`s before the panels.
const PANEL_HEADER: usize = 3;

/// The bounce uniform for `panels`: `[count, 1/r², knee, wrap]`, the bounce
/// colour times intensity, `[picture min, picture gain, 0, 0]`, then
/// [`MAX_PANELS`] centres `[x, y, z, 0]` and [`MAX_PANELS`] half rectangles
/// `[hx, hz, 0, 0]` (inset by [`BOUNCE_CORE_INSET`]), unused ones zero.
/// Always [`PANEL_UNIFORM_VEC4S`] long, whatever the level holds.
pub fn panel_uniform(panels: &[CeilingPanel]) -> Vec<[f32; 4]> {
    let used = &panels[..panels.len().min(MAX_PANELS)];
    let color = hex_to_linear(FILL) * BOUNCE_INTENSITY;
    let mut out = vec![[0.0; 4]; PANEL_UNIFORM_VEC4S];
    out[0] = [
        used.len() as f32,
        1.0 / (BOUNCE_RADIUS * BOUNCE_RADIUS),
        BOUNCE_KNEE,
        BOUNCE_WRAP,
    ];
    out[1] = color.extend(0.0).to_array();
    out[2] = [PICTURE_SHADE_MIN, PICTURE_SHADE_GAIN, 0.0, 0.0];
    for (i, panel) in used.iter().enumerate() {
        out[PANEL_HEADER + i] = panel.center.extend(0.0).to_array();
        let half = bounce_half(panel);
        out[PANEL_HEADER + MAX_PANELS + i] = [half.x, half.y, 0.0, 0.0];
    }
    out
}

/// The bounce's strength at `p` on a surface facing `n`, 0..1, exactly as
/// the shaders compute it (`bounce_strength`): multiply by
/// [`BOUNCE_INTENSITY`] for irradiance.
pub fn bounce_strength(panels: &[CeilingPanel], p: Vec3, n: Vec3) -> f32 {
    let inv_r2 = 1.0 / (BOUNCE_RADIUS * BOUNCE_RADIUS);
    let mut dir = Vec3::ZERO;
    let mut sum = 0.0;
    for panel in &panels[..panels.len().min(MAX_PANELS)] {
        let c = Vec2::new(panel.center.x, panel.center.z);
        let half = bounce_half(panel);
        let q = Vec2::new(p.x, p.z).clamp(c - half, c + half);
        let v = Vec3::new(q.x - p.x, panel.center.y - p.y, q.y - p.z);
        let g = 1.0 / (1.0 + v.length_squared() * inv_r2);
        let f = g * g;
        dir += v * f;
        sum += f;
    }
    let cos = n.dot(dir) / dir.length().max(1e-4);
    let e = sum * ((cos + BOUNCE_WRAP) / (1.0 + BOUNCE_WRAP)).clamp(0.0, 1.0);
    e / (e + BOUNCE_KNEE)
}

/// A hung picture's brightness at `p` facing `n` (`picture_shade` in the
/// shader): [`PICTURE_SHADE_MIN`] rising to 1 with the bounce.
pub fn picture_shade(panels: &[CeilingPanel], p: Vec3, n: Vec3) -> f32 {
    let t = (bounce_strength(panels, p, n) * PICTURE_SHADE_GAIN).min(1.0);
    PICTURE_SHADE_MIN + (1.0 - PICTURE_SHADE_MIN) * t
}

/// A `0xRRGGBB` sRGB colour as linear RGB, as three's `Color` stores it.
pub fn hex_to_linear(hex: u32) -> Vec3 {
    let channel = |shift: u32| srgb_to_linear(((hex >> shift) & 0xff) as u8);
    Vec3::new(channel(16), channel(8), channel(0))
}

/// The rig as the shader consumes it: linear colours times intensity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lights {
    pub sky: Vec3,
    pub ground: Vec3,
    pub ambient: Vec3,
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
}

impl Lights {
    pub fn gallery() -> Self {
        Self {
            sky: hex_to_linear(FILL) * HEMI_INTENSITY,
            ground: hex_to_linear(GROUND_BOUNCE) * HEMI_INTENSITY,
            ambient: hex_to_linear(FILL) * AMBIENT_INTENSITY,
            sun_dir: SUN_POSITION.normalize(),
            sun_color: hex_to_linear(SUN_COLOR) * SUN_INTENSITY,
        }
    }

    /// Diffuse-only shading of a flat surface with albedo `albedo` (linear)
    /// and normal `n`, as the shader computes it without maps, specular or
    /// the bounce (add [`Lights::bounce_irradiance`] for that).
    pub fn shade_diffuse(&self, albedo: Vec3, n: Vec3) -> Vec3 {
        let weight = 0.5 * n.y + 0.5;
        let irradiance = self.ambient
            + self.ground.lerp(self.sky, weight)
            + self.sun_color * n.dot(self.sun_dir).max(0.0);
        irradiance * albedo / std::f32::consts::PI
    }

    /// The bounce's irradiance at `p` facing `n`, linear, to add to the rig's.
    pub fn bounce_irradiance(panels: &[CeilingPanel], p: Vec3, n: Vec3) -> Vec3 {
        hex_to_linear(FILL) * BOUNCE_INTENSITY * bounce_strength(panels, p, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linear_to_srgb_byte;
    use gallery_core::Level;

    /// The plaster base white #ebe8e1.
    const PLASTER: u32 = 0xeb_e8_e1;

    fn bytes(c: Vec3) -> [u8; 3] {
        [c.x, c.y, c.z].map(linear_to_srgb_byte)
    }

    /// The rig as it was before the bounce took part of the ambient.
    fn shaded(n: Vec3) -> [u8; 3] {
        let lights = Lights::gallery();
        let given = hex_to_linear(FILL) * AMBIENT_GIVEN_TO_BOUNCE;
        let albedo = hex_to_linear(PLASTER);
        bytes(lights.shade_diffuse(albedo, n) + given * albedo / std::f32::consts::PI)
    }

    /// Plaster at `p` facing `n` with the bounce, as sRGB bytes.
    fn lit(panels: &[CeilingPanel], p: Vec3, n: Vec3) -> [u8; 3] {
        let lights = Lights::gallery();
        let albedo = hex_to_linear(PLASTER);
        let bounce = Lights::bounce_irradiance(panels, p, n) * albedo / std::f32::consts::PI;
        bytes(lights.shade_diffuse(albedo, n) + bounce)
    }

    fn luma(c: [u8; 3]) -> u32 {
        c.iter().map(|&x| u32::from(x)).sum()
    }

    #[test]
    fn the_uniform_holds_the_levels_panels_in_a_fixed_size() {
        let panels = Level::compile().ceiling_panels();
        let u = panel_uniform(&panels);
        assert_eq!(u.len(), PANEL_UNIFORM_VEC4S);
        assert_eq!(u[0][0], panels.len() as f32);
        for (i, panel) in panels.iter().enumerate() {
            assert_eq!(u[PANEL_HEADER + i], panel.center.extend(0.0).to_array());
            let half = u[PANEL_HEADER + MAX_PANELS + i];
            assert!((half[0] - (panel.half.x - BOUNCE_CORE_INSET)).abs() < 1e-6);
        }
        // Past the level's panels the slots are empty.
        assert_eq!(u[PANEL_HEADER + panels.len()], [0.0; 4]);
        // As many panels again as the array holds: the count stops at the
        // array, and the uniform keeps its size.
        let many: Vec<CeilingPanel> = panels
            .iter()
            .cycle()
            .take(MAX_PANELS * 2)
            .copied()
            .collect();
        let u = panel_uniform(&many);
        assert_eq!(u.len(), PANEL_UNIFORM_VEC4S);
        assert_eq!(u[0][0], MAX_PANELS as f32);
        // The bytes match the shaders' `Panels` (3 + 2 × 128 vec4s).
        assert_eq!(size_of_val(u.as_slice()), (3 + 2 * 128) * 16);
    }

    #[test]
    fn walls_brighten_towards_the_panels_and_stay_under_them() {
        let panels = Level::compile().ceiling_panels();
        // The west perimeter wall faces +X, under the column of cells at x = -14.
        let at = |y: f32, z: f32| lit(&panels, Vec3::new(-15.6, y, z), Vec3::X);
        assert!(luma(at(5.8, -8.0)) > luma(at(1.6, -8.0)));
        assert!(luma(at(1.6, -8.0)) > luma(at(0.1, -13.6)));
        // The brightest wall point, hard under the ceiling, is still under
        // the panel's own colour.
        let panel = bytes(hex_to_linear(PANEL_COLOR));
        let brightest = (0..=60)
            .map(|i| at(i as f32 * 0.1, -8.0))
            .max_by_key(|&c| luma(c))
            .unwrap_or_default();
        assert!(luma(brightest) < luma(panel), "{brightest:?} vs {panel:?}");
        // The floor in the middle of the room takes more than in a corner.
        let floor = |x: f32, z: f32| bounce_strength(&panels, Vec3::new(x, 0.0, z), Vec3::Y);
        assert!(floor(0.0, 0.0) > floor(-15.6, -13.6));
    }

    #[test]
    fn a_picture_under_a_panel_takes_a_little_more_and_never_washes_out() {
        let panels = Level::compile().ceiling_panels();
        let shade = |z: f32| picture_shade(&panels, Vec3::new(-15.6, 1.6, z), Vec3::X);
        // Cell centres sit at z = -12 and -8; -10 is between their panels.
        assert!(shade(-8.0) > shade(-10.0));
        for y in 0..=60 {
            let s = picture_shade(&panels, Vec3::new(-15.6, y as f32 * 0.1, -8.0), Vec3::X);
            assert!((PICTURE_SHADE_MIN..=1.0).contains(&s), "{s}");
        }
    }

    #[test]
    fn the_hall_is_lit_from_its_lantern_and_darkens_away_from_it() {
        let panels = Level::of(gallery_core::Space::Hall).ceiling_panels();
        assert!(panels.len() <= MAX_PANELS, "{} panes", panels.len());
        let u = panel_uniform(&panels);
        assert_eq!(u[0][0], panels.len() as f32);
        // The floor under the lantern takes more than a far corner.
        let floor = |x: f32, z: f32| bounce_strength(&panels, Vec3::new(x, 0.0, z), Vec3::Y);
        assert!(floor(5.0, 0.0) > 2.0 * floor(-19.0, -9.0));
        // The long wall at picture height, under the lantern and at its ends.
        let wall = |x: f32| lit(&panels, Vec3::new(x, 1.6, -9.6), Vec3::Z);
        assert!(luma(wall(0.0)) > luma(wall(-19.0)));
        // The brightest point under the lantern stays under the panes.
        let panel = bytes(hex_to_linear(PANEL_COLOR));
        assert!(luma(lit(&panels, Vec3::new(5.0, 10.0, 6.0), Vec3::NEG_Z)) < luma(panel));
    }

    fn close(a: [u8; 3], b: [u8; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
    }

    /// WORKLOG [30] verified the rig "with three's colour math": walls facing
    /// the sun RGB(247, 240, 227) and RGB(243, 236, 223), walls facing away
    /// RGB(221, 216, 204), ceiling RGB(213, 206, 193).
    #[test]
    fn rig_reproduces_the_worklog_colours() {
        assert!(
            close(shaded(Vec3::X), [247, 240, 227]),
            "{:?}",
            shaded(Vec3::X)
        );
        assert!(
            close(shaded(Vec3::Z), [243, 236, 223]),
            "{:?}",
            shaded(Vec3::Z)
        );
        assert!(
            close(shaded(Vec3::NEG_X), [221, 216, 204]),
            "{:?}",
            shaded(Vec3::NEG_X)
        );
        assert!(
            close(shaded(Vec3::NEG_Y), [213, 206, 193]),
            "{:?}",
            shaded(Vec3::NEG_Y)
        );
    }

    #[test]
    fn sun_weights_match_the_worklog() {
        // "+X walls take 0.55 of it, +Z walls 0.45, the floor 0.70".
        let d = Lights::gallery().sun_dir;
        assert!(
            (d.x - 0.55).abs() < 0.01 && (d.z - 0.45).abs() < 0.01 && (d.y - 0.70).abs() < 0.01
        );
    }
}
