//! The Dynamics tab ([399]): the brush's preset (`zyme_brush::Preset`,
//! its `dynamics.json`) as the panel's sliders show it, and the test sheet
//! a stroke tries it on (`zyme_canvas::sheet`).
//!
//! The sliders are Z's and Promise's (`ZBrushSettings` and the options
//! bar's Spacing, through `brush_glue!`): percents of the size and of full,
//! whole degrees, the same ranges. A slider moved sets only its own value,
//! so a preset off the sliders' grid (spacing 0.333, say) is kept as
//! written until that one slider is moved, and is never a change just for
//! being shown rounded (`same`).

use zyme_brush::Preset;
use zyme_canvas::Stencil;
use zyme_canvas::sheet::Sheet;

/// The panel's controls, by the index `dynamic-changed` gives.
pub const SPACING: usize = 0;
pub const FLOW: usize = 1;
pub const SIZE_JITTER: usize = 2;
pub const SCATTER: usize = 3;
pub const FLOW_JITTER: usize = 4;
pub const ANGLE: usize = 5;
pub const ANGLE_JITTER: usize = 6;
pub const FOLLOW: usize = 7;

/// `preset` as the panel shows it, by control: percents (Spacing and
/// Scatter of the size, the rest of full), the angle in degrees, Follow
/// stroke 1 or 0. Not rounded: the sliders show whole numbers.
pub fn shown(preset: &Preset) -> [f32; 8] {
    [
        preset.spacing * 100.0,
        preset.flow * 100.0,
        preset.size_jitter * 100.0,
        preset.scatter * 100.0,
        preset.flow_jitter * 100.0,
        preset.angle,
        preset.angle_jitter * 100.0,
        if preset.follow { 1.0 } else { 0.0 },
    ]
}

/// The control `index` was moved to `value` (as the panel shows it): only
/// that one of `preset`'s values changes.
pub fn set(preset: &mut Preset, index: usize, value: f32) {
    let share = value / 100.0;
    match index {
        SPACING => preset.spacing = share,
        FLOW => preset.flow = share,
        SIZE_JITTER => preset.size_jitter = share,
        SCATTER => preset.scatter = share,
        FLOW_JITTER => preset.flow_jitter = share,
        ANGLE => preset.angle = value,
        ANGLE_JITTER => preset.angle_jitter = share,
        FOLLOW => preset.follow = value != 0.0,
        _ => {}
    }
}

/// The two read the same on the sliders, whole percents and whole
/// degrees: the designer's "changed" is whether they don't.
pub fn same(a: &Preset, b: &Preset) -> bool {
    shown(a).iter().zip(shown(b)).all(|(x, y)| x.round() == y.round())
}

/// The test sheet and what a stroke on it needs: the open mask as a tip,
/// made at the first press after the mask changed.
pub struct Trial {
    pub sheet: Sheet,
    tip: Option<Stencil>,
    /// Each stroke's randomness: the next stroke's seed.
    strokes: u64,
}

impl Trial {
    pub fn new() -> Trial {
        Trial { sheet: Sheet::new(1, 1), tip: None, strokes: 0 }
    }

    /// The mask changed: the next press makes its tip again.
    pub fn forget_tip(&mut self) {
        self.tip = None;
    }

    /// A press `at` a place in pixels on a sheet of `sheet` pixels (made
    /// anew if the sheet on screen changed size): a stroke of `mask` at
    /// `size` pixels, laid by `preset`. True if it drew.
    pub fn press(&mut self, mask: &Mask<'_>, preset: &Preset, size: f32, at: (f32, f32), sheet: (u32, u32)) -> bool {
        if self.sheet.size() != sheet {
            self.sheet = Sheet::new(sheet.0, sheet.1);
        }
        let tip = self.tip.get_or_insert_with(|| Stencil::new("trial", mask.to_brush()));
        self.strokes += 1;
        self.sheet.press(tip, preset, size, self.strokes, at.0, at.1)
    }
}

/// The open mask, 0–1 a pixel, as the renderer gave it.
pub struct Mask<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [f32],
}

impl Mask<'_> {
    /// As a brush's mask is saved: 16 bits.
    pub fn to_brush(&self) -> zyme_brush::Mask {
        zyme_brush::Mask { width: self.width, height: self.height, data: to_u16(self.data) }
    }
}

/// 0–1 values as a brush's 16-bit mask holds them.
pub fn to_u16(values: &[f32]) -> Vec<u16> {
    values.iter().map(|v| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each control sets its own value and no other, and reads back as it
    /// was set.
    #[test]
    fn each_control_sets_its_own_value() {
        for (index, value) in [(SPACING, 25.0), (FLOW, 40.0), (SCATTER, 250.0), (ANGLE, 45.0), (FOLLOW, 1.0)] {
            let mut preset = Preset::default();
            set(&mut preset, index, value);
            let (now, before) = (shown(&preset), shown(&Preset::default()));
            for (i, (a, b)) in now.iter().zip(before).enumerate() {
                if i == index {
                    assert!((a - value).abs() < 1e-4, "control {index}: {a}");
                } else {
                    assert_eq!(*a, b, "control {index} moved control {i}");
                }
            }
        }
    }

    /// A loaded value off the sliders' grid is no change for being shown
    /// rounded, nor when its slider is set to the whole number it shows;
    /// another whole number is.
    #[test]
    fn a_value_shown_rounded_is_no_change() {
        let loaded = Preset { spacing: 0.333, flow: 0.876, angle: 12.4, ..Preset::default() };
        assert!(same(&loaded, &loaded));
        let mut moved = loaded;
        set(&mut moved, SPACING, 33.0);
        assert!(same(&moved, &loaded), "set to the 33 it showed");
        assert_eq!(moved.flow, 0.876, "the others kept as written");
        set(&mut moved, SPACING, 34.0);
        assert!(!same(&moved, &loaded));
        let mut followed = loaded;
        set(&mut followed, FOLLOW, 1.0);
        assert!(!same(&followed, &loaded));
    }
}
