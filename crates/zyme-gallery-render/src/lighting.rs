//! The light rig, ported from `src/lighting.js`: a hemisphere, an ambient and
//! one shadowless directional light. No spot lights, no shadow maps. All of it
//! is static.

use glam::Vec3;

use crate::srgb_to_linear;

/// Fill tint: near-white, faintly warm (`FILL`).
pub const FILL: u32 = 0xff_fd_f8;
/// Hemisphere ground term, the bounce off the wood floor (`GROUND_BOUNCE`).
pub const GROUND_BOUNCE: u32 = 0xd9_d2_c8;
pub const HEMI_INTENSITY: f32 = 1.55;
pub const AMBIENT_INTENSITY: f32 = 1.43;
pub const SUN_COLOR: u32 = 0xff_fa_f0;
pub const SUN_INTENSITY: f32 = 1.4;
/// The directional light's position; its target is the origin, so the light
/// direction is simply this, normalised.
pub const SUN_POSITION: Vec3 = Vec3::new(11.0, 14.0, 9.0);
/// Ceiling panel colour (unlit).
pub const PANEL_COLOR: u32 = 0xff_fd_f5;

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
    /// and normal `n`, as the shader computes it without maps or specular.
    /// Used to check the rig against the numbers recorded in WORKLOG [30].
    pub fn shade_diffuse(&self, albedo: Vec3, n: Vec3) -> Vec3 {
        let weight = 0.5 * n.y + 0.5;
        let irradiance = self.ambient
            + self.ground.lerp(self.sky, weight)
            + self.sun_color * n.dot(self.sun_dir).max(0.0);
        irradiance * albedo / std::f32::consts::PI
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linear_to_srgb_byte;

    fn shaded(n: Vec3) -> [u8; 3] {
        let lights = Lights::gallery();
        // The plaster base white #ebe8e1.
        let c = lights.shade_diffuse(hex_to_linear(0xeb_e8_e1), n);
        [c.x, c.y, c.z].map(linear_to_srgb_byte)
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
