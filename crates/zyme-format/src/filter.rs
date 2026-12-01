//! A layer's filter ([433]): the CSS filter functions Zyme Draw draws its
//! cards' colour with, `hue-rotate()`, `saturate()`, `brightness()` and
//! `contrast()`, as the W3C Filter Effects spec defines them. Beside a
//! layer's own [`Adjust`] (Photoshop's and GIMP's curves), not instead of
//! it: these multiply, so 200 % brightness doubles every channel.
//!
//! [`Adjust`]: crate::Adjust

use serde::{Deserialize, Serialize};

use crate::{UNIT, byte};

/// The CSS filter functions on a layer's pixels, live, as its [`Adjust`]
/// is: in that order, `hue-rotate()`, `saturate()`, `brightness()`,
/// `contrast()`, the order Zyme Draw writes them in (Hue's `hue-rotate
/// saturate brightness`, Ghost's and Stain's `brightness contrast`). In
/// the manifest it's the layer's `filter` entry, each function left out
/// at "no change", the entry when they all are:
///
/// ```json
/// "filter": { "brightness": 150.0, "contrast": 80.0 }
/// ```
///
/// A reader that doesn't know it skips it and shows the layer unfiltered.
///
/// [`Adjust`]: crate::Adjust
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    /// Degrees round the wheel: CSS `hue-rotate()`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hue_rotate: f32,
    /// Percent, 100 unchanged, 0 grey: CSS `saturate()`.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub saturate: f32,
    /// Percent, 100 unchanged, 200 twice each channel: CSS `brightness()`.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub brightness: f32,
    /// Percent, 100 unchanged, 0 flat mid-grey: CSS `contrast()`.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub contrast: f32,
    /// The grey `saturate()` pulls toward: CSS's (Rec. 709's weights, the
    /// default), or Rec. 601's for a card that greys as Zyme Draw's own
    /// pixel loops do (Char's `scorch`). Opt-in: left out of the manifest
    /// at the default, so every layer writes and reads as before.
    #[serde(default, skip_serializing_if = "Luma::is_css")]
    pub luma: Luma,
}

/// The weights a grey is taken with (`Filter::luma`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Luma {
    /// CSS's `saturate()` (Filter Effects): 0.213, 0.715, 0.072.
    #[default]
    Rec709,
    /// 0.299, 0.587, 0.114: Zyme Draw's `char.jsx` and `shatter.js`.
    Rec601,
}

impl Luma {
    fn is_css(&self) -> bool {
        *self == Luma::Rec709
    }

    /// The red, green and blue weights.
    fn weights(self) -> [f32; 3] {
        match self {
            Luma::Rec709 => [0.213, 0.715, 0.072],
            Luma::Rec601 => [0.299, 0.587, 0.114],
        }
    }
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn whole() -> f32 {
    100.0
}

fn is_whole(value: &f32) -> bool {
    *value == 100.0
}

/// The most a percentage goes to: ten times. CSS sets no top; Zyme Draw's
/// sliders stop at 200.
const MOST_PERCENT: f32 = 1000.0;

impl Default for Filter {
    fn default() -> Self {
        Filter::NONE
    }
}

impl Filter {
    /// Every function at "no change".
    pub const NONE: Filter =
        Filter { hue_rotate: 0.0, saturate: 100.0, brightness: 100.0, contrast: 100.0, luma: Luma::Rec709 };

    /// Only brightness and contrast, in percent: Ghost's and Stain's.
    pub fn brightness_contrast(brightness: f32, contrast: f32) -> Self {
        Filter { brightness, contrast, ..Filter::NONE }
    }

    /// It changes nothing.
    pub fn is_none(&self) -> bool {
        self.chain().is_none()
    }

    /// Each value in its range (percentages 0–1000, as CSS takes no
    /// negative one), one that isn't a number at "no change".
    pub fn clamped(&self) -> Self {
        let percent = |v: f32| if v.is_finite() { v.clamp(0.0, MOST_PERCENT) } else { 100.0 };
        Filter {
            hue_rotate: if self.hue_rotate.is_finite() { self.hue_rotate } else { 0.0 },
            saturate: percent(self.saturate),
            brightness: percent(self.brightness),
            contrast: percent(self.contrast),
            luma: self.luma,
        }
    }

    /// One straight-alpha RGBA pixel through it, its alpha kept.
    pub fn filter(&self, pixel: [u8; 4]) -> [u8; 4] {
        let mut pixel = pixel;
        if let Some(chain) = self.chain() {
            chain.pixel(&mut pixel);
        }
        pixel
    }

    /// What the pixels go through, clamped; `None` when it changes nothing.
    pub(crate) fn chain(&self) -> Option<Chain> {
        let Filter { hue_rotate, saturate, brightness, contrast, luma } = self.clamped();
        let turn = (hue_rotate.rem_euclid(360.0) != 0.0).then(|| hue_matrix(hue_rotate));
        let saturate = (saturate != 100.0).then(|| saturate_matrix(saturate / 100.0, luma));
        let brightness = (brightness != 100.0).then_some(brightness / 100.0);
        let contrast = (contrast != 100.0).then_some(contrast / 100.0);
        let any = turn.is_some() || saturate.is_some() || brightness.is_some() || contrast.is_some();
        any.then_some(Chain { turn, saturate, brightness, contrast })
    }
}

/// A 3 × 3 matrix on (R, G, B), rows the outputs.
type Matrix = [[f32; 3]; 3];

/// `hue-rotate()`'s matrix (Filter Effects §"hue-rotate", the
/// `feColorMatrix` `hueRotate` type), `degrees` round.
fn hue_matrix(degrees: f32) -> Matrix {
    let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
    let (sin, cos) = (sin as f32, cos as f32);
    [
        [0.213 + cos * 0.787 - sin * 0.213, 0.715 - cos * 0.715 - sin * 0.715, 0.072 - cos * 0.072 + sin * 0.928],
        [0.213 - cos * 0.213 + sin * 0.143, 0.715 + cos * 0.285 + sin * 0.140, 0.072 - cos * 0.072 - sin * 0.283],
        [0.213 - cos * 0.213 - sin * 0.787, 0.715 - cos * 0.715 + sin * 0.715, 0.072 + cos * 0.928 + sin * 0.072],
    ]
}

/// `saturate()`'s matrix (the `feColorMatrix` `saturate` type), `s` the
/// amount, 1 unchanged, toward `luma`'s grey: each channel is
/// `grey + (c − grey)·s`.
fn saturate_matrix(s: f32, luma: Luma) -> Matrix {
    let [r, g, b] = luma.weights();
    [
        [r + (1.0 - r) * s, g - g * s, b - b * s],
        [r - r * s, g + (1.0 - g) * s, b - b * s],
        [r - r * s, g - g * s, b + (1.0 - b) * s],
    ]
}

/// [`Filter`] worked out for the pixels: each function that changes
/// anything, in its order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Chain {
    turn: Option<Matrix>,
    saturate: Option<Matrix>,
    brightness: Option<f32>,
    contrast: Option<f32>,
}

impl Chain {
    /// One pixel through the functions, as a browser's canvas draws a
    /// `filter`: on the colour without its alpha, in sRGB values as
    /// stored, each function's result held to 0–1 before the next, rounded
    /// to bytes once at the end. `brightness()` multiplies each channel;
    /// `contrast()` is `(c − ½)·k + ½`. Alpha stays; a clear pixel is
    /// left alone.
    #[inline]
    pub(crate) fn pixel(&self, pixel: &mut [u8; 4]) {
        if pixel[3] == 0 {
            return;
        }
        let mut rgb = [UNIT[usize::from(pixel[0])], UNIT[usize::from(pixel[1])], UNIT[usize::from(pixel[2])]];
        for matrix in [self.turn, self.saturate].iter().flatten() {
            let [r, g, b] = rgb;
            rgb = matrix.map(|row| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 1.0));
        }
        if let Some(k) = self.brightness {
            rgb = rgb.map(|c| (c * k).clamp(0.0, 1.0));
        }
        if let Some(k) = self.contrast {
            rgb = rgb.map(|c| ((c - 0.5) * k + 0.5).clamp(0.0, 1.0));
        }
        for (out, c) in pixel.iter_mut().zip(rgb) {
            *out = byte(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [433]: 200 % brightness doubles a channel, held at white; 50 %
    /// halves it; contrast scales about the middle; alpha stays.
    #[test]
    fn brightness_and_contrast_multiply_as_css_does() {
        let bc = Filter::brightness_contrast;
        assert_eq!(bc(200.0, 100.0).filter([60, 100, 200, 77]), [120, 200, 255, 77], "twice, clamped");
        assert_eq!(bc(50.0, 100.0).filter([60, 100, 201, 255]), [30, 50, 101, 255], "half");
        assert_eq!(bc(100.0, 200.0).filter([64, 128, 200, 255]), [1, 129, 255, 255], "(c − ½)·2 + ½");
        assert_eq!(bc(100.0, 0.0).filter([10, 200, 90, 255]), [128, 128, 128, 255], "flat grey");
        // Brightness first: 200 % then 50 % contrast is not the other way.
        assert_eq!(bc(200.0, 50.0).filter([100, 100, 100, 255]), [164, 164, 164, 255]);
        assert_eq!(bc(150.0, 130.0).filter([10, 20, 30, 0]), [10, 20, 30, 0], "a clear pixel is left alone");
        assert!(Filter::NONE.is_none() && Filter::default().is_none());
        assert!(Filter { hue_rotate: 360.0, ..Filter::NONE }.is_none(), "a whole turn");
        assert!(!bc(25.0, 100.0).is_none());
    }

    /// `saturate()` and `hue-rotate()` are CSS's matrices, not HSL: 0 %
    /// saturation is the luminance-weighted grey, and a turn of 180° keeps
    /// a grey grey.
    #[test]
    fn saturate_and_hue_rotate_are_the_colour_matrices() {
        let grey = Filter { saturate: 0.0, ..Filter::NONE };
        // 0.213·200 + 0.715·100 + 0.072·50 = 117.7.
        assert_eq!(grey.filter([200, 100, 50, 255]), [118, 118, 118, 255]);
        let turned = Filter { hue_rotate: 180.0, ..Filter::NONE };
        assert_eq!(turned.filter([90, 90, 90, 255]), [90, 90, 90, 255]);
        // Red half way round: the matrix's first column, cos −1, sin 0.
        assert_eq!(turned.filter([255, 0, 0, 255]), [0, 109, 109, 255]);
        let more = Filter { saturate: 200.0, ..Filter::NONE };
        assert_eq!(more.filter([150, 100, 100, 255]), [189, 89, 89, 255]);
    }

    /// Rec. 601's grey is a choice, toward 0.299·R + 0.587·G + 0.114·B:
    /// Zyme Draw's Char at Saturation and Darken 50% on pure green,
    /// `(lum + (c − lum)·½)·½`, is (37.4, 101.2, 37.4). It's written out
    /// and read back; the default isn't written.
    #[test]
    fn rec_601_s_grey_is_a_choice() {
        let grey = Filter { saturate: 0.0, luma: Luma::Rec601, ..Filter::NONE };
        // 0.299·200 + 0.587·100 + 0.114·50 = 124.2.
        assert_eq!(grey.filter([200, 100, 50, 255]), [124, 124, 124, 255]);
        let char = Filter { saturate: 50.0, brightness: 50.0, luma: Luma::Rec601, ..Filter::NONE };
        assert_eq!(char.filter([0, 255, 0, 255]), [37, 101, 37, 255]);
        assert!(Filter { luma: Luma::Rec601, ..Filter::NONE }.is_none(), "no saturate, no change");
        let json = serde_json::to_string(&char).expect("json");
        assert_eq!(json, r#"{"saturate":50.0,"brightness":50.0,"luma":"rec601"}"#);
        assert_eq!(serde_json::from_str::<Filter>(&json).expect("read"), char);
    }

    /// Left out at "no change", so a layer without one writes as before;
    /// one read back is what was written.
    #[test]
    fn a_filter_writes_only_what_it_changes() {
        assert_eq!(serde_json::to_string(&Filter::NONE).expect("json"), "{}");
        let filter = Filter { hue_rotate: -30.0, brightness: 150.0, ..Filter::NONE };
        let json = serde_json::to_string(&filter).expect("json");
        assert_eq!(json, r#"{"hue_rotate":-30.0,"brightness":150.0}"#);
        assert_eq!(serde_json::from_str::<Filter>(&json).expect("read"), filter);
        assert_eq!(serde_json::from_str::<Filter>("{}").expect("read"), Filter::NONE);
    }
}
