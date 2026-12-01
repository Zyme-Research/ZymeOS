//! The blends Steep and Cure lay over the whole piece, as the browser's
//! canvas draws them (`globalCompositeOperation`, the W3C Compositing and
//! Blending spec on sRGB-encoded values): `multiply`, `screen`, `overlay`
//! and `color` for Steep's dye, `soft-light` for Cure's piece over itself.
//!
//! Three of them aren't among `zyme_format::Blend`'s five, and Z and
//! Promise match that enum exhaustively, so the washes don't add to it:
//! each is worked out here, in full, into a layer the piece's own normal
//! blend lays down at the influence's opacity. The spec's source-over with
//! a blend is a plain source-over of Cs′ = (1 − αb)·Cs + αb·B(Cb, Cs), so
//! a layer holding Cs′, at the source's alpha, gives the blend's result
//! exactly; opacity on it is the influence, as on Zyme Draw's rect and
//! image, and the commit's flatten bakes it in.

use image::RgbaImage;

use super::Rgb;

/// A blend a wash lays down with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    /// Non-separable: the source's hue and saturation, the backdrop's
    /// luminosity.
    Color,
}

impl Mode {
    /// The spec's separable B(Cb, Cs) on one channel, 0–1; `Color` isn't
    /// separable and reads as the source here.
    pub fn channel(self, cb: f32, cs: f32) -> f32 {
        match self {
            Mode::Multiply => cb * cs,
            Mode::Screen => screen(cb, cs),
            // HardLight(Cs, Cb): the backdrop decides.
            Mode::Overlay => {
                if cb <= 0.5 {
                    cs * 2.0 * cb
                } else {
                    screen(cs, 2.0 * cb - 1.0)
                }
            }
            Mode::SoftLight => {
                if cs <= 0.5 {
                    cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
                } else {
                    let d = if cb <= 0.25 { ((16.0 * cb - 12.0) * cb + 4.0) * cb } else { cb.sqrt() };
                    cb + (2.0 * cs - 1.0) * (d - cb)
                }
            }
            Mode::Color => cs,
        }
    }

    /// B(Cb, Cs) on a colour, 0–1 each channel.
    pub fn colour(self, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
        match self {
            Mode::Color => set_lum(cs, lum(cb)),
            _ => std::array::from_fn(|i| self.channel(cb[i], cs[i])),
        }
    }
}

fn screen(cb: f32, cs: f32) -> f32 {
    cb + cs - cb * cs
}

/// The spec's Lum.
fn lum([r, g, b]: [f32; 3]) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

/// The spec's SetLum, with its ClipColor.
fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    let c = c.map(|v| v + d);
    let l = lum(c);
    let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let mut c = c;
    if n < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

fn unit(byte: u8) -> f32 {
    f32::from(byte) / 255.0
}

/// As `zyme_format` rounds: to the nearest byte.
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Steep's layer: `dye` blended over `below` with `mode`, an opaque fill
/// over every pixel, as Zyme Draw's full-canvas rect.
pub fn dye(below: &RgbaImage, mode: Mode, dye: Rgb) -> RgbaImage {
    let cs = dye.map(unit);
    // Separable: each channel's B for every backdrop byte, once.
    let table: [[f32; 256]; 3] = std::array::from_fn(|i| std::array::from_fn(|v| mode.channel(unit(v as u8), cs[i])));
    each_pixel(below, |[r, g, b, a]| {
        let blended = match mode {
            Mode::Color => mode.colour([r, g, b].map(unit), cs),
            _ => [table[0][usize::from(r)], table[1][usize::from(g)], table[2][usize::from(b)]],
        };
        let ab = unit(a);
        let [r, g, b] = std::array::from_fn(|i| byte((1.0 - ab) * cs[i] + ab * blended[i]));
        [r, g, b, u8::MAX]
    })
}

/// Cure's layer: `below` soft-lit over itself, at its own alpha, as Zyme
/// Draw lays the master over the canvas.
pub fn cure(below: &RgbaImage) -> RgbaImage {
    let table: [f32; 256] = std::array::from_fn(|v| Mode::SoftLight.channel(unit(v as u8), unit(v as u8)));
    each_pixel(below, |[r, g, b, a]| {
        let ab = unit(a);
        let [r, g, b] = [r, g, b].map(|c| byte((1.0 - ab) * unit(c) + ab * table[usize::from(c)]));
        [r, g, b, a]
    })
}

/// `below` with `f` on every pixel, in bands of rows on their own threads.
fn each_pixel(below: &RgbaImage, f: impl Fn([u8; 4]) -> [u8; 4] + Sync) -> RgbaImage {
    let mut out = below.clone();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let raw: &mut [u8] = &mut out;
    let band = (raw.len() / 4).div_ceil(threads).max(1) * 4;
    let f = &f;
    std::thread::scope(|scope| {
        for rows in raw.chunks_mut(band) {
            scope.spawn(move || rows.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| *pixel = f(*pixel)));
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use image::Rgba;
    use zyme_format::{Blend, Document, Layer, flatten};

    use super::*;

    fn one(pixel: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(1, 1, Rgba(pixel))
    }

    /// The wash's layer over the piece at `influence`, flattened.
    fn over(below: [u8; 4], layer: RgbaImage, influence: f32) -> [u8; 4] {
        let mut doc = Document::new(1, 1);
        doc.layers.push(Layer::new("piece", one(below)));
        let mut wash = Layer::new("wash", layer);
        wash.props.opacity = influence;
        doc.layers.push(wash);
        flatten(&doc).get_pixel(0, 0).0
    }

    /// Multiply and screen are the format's own blends of the same name:
    /// the dye laid as a plain colour layer in `Blend::Multiply` or
    /// `Blend::Screen` gives the same bytes, opaque or not, at any
    /// influence.
    #[test]
    fn multiply_and_screen_are_the_format_s() {
        let dyes = [[160, 106, 58], [17, 200, 240]];
        let pieces = [[200, 100, 50, 255], [10, 128, 250, 255], [90, 60, 30, 128], [0, 0, 0, 0]];
        for (mode, blend) in [(Mode::Multiply, Blend::Multiply), (Mode::Screen, Blend::Screen)] {
            for d in dyes {
                for piece in pieces {
                    for influence in [0.35, 1.0] {
                        let mut doc = Document::new(1, 1);
                        doc.layers.push(Layer::new("piece", one(piece)));
                        let mut fill = Layer::new("dye", one([d[0], d[1], d[2], 255]));
                        fill.props.blend = blend;
                        fill.props.opacity = influence;
                        doc.layers.push(fill);
                        let format = flatten(&doc).get_pixel(0, 0).0;
                        let ours = over(piece, dye(&one(piece), mode, d), influence);
                        for (a, b) in format.iter().zip(ours) {
                            assert!(
                                a.abs_diff(b) <= 1,
                                "{mode:?} {d:?} on {piece:?} at {influence}: {format:?} {ours:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Overlay, color and soft light at the spec's formulas, worked by
    /// hand.
    #[test]
    fn overlay_color_and_soft_light_are_the_spec_s() {
        // Overlay: 0.2 under 0.6 is 0.6 × 0.4; 0.8 under 0.6 screens 0.6
        // with 0.6.
        assert_eq!(dye(&one([51, 204, 0, 255]), Mode::Overlay, [153, 153, 153]).get_pixel(0, 0).0, [61, 214, 0, 255]);
        // Color: pure red at the luminosity of (0.2, 0.4, 0.6), 0.362,
        // clipped back into range.
        assert_eq!(dye(&one([51, 102, 153, 255]), Mode::Color, [255, 0, 0]).get_pixel(0, 0).0, [255, 23, 23, 255]);
        // Soft light of 0.2 over itself, 0.104, and of 0.8, 0.8 + 0.6 ×
        // (√0.8 − 0.8); the alpha kept.
        assert_eq!(cure(&one([51, 204, 51, 200])).get_pixel(0, 0).0[3], 200);
        assert_eq!(cure(&one([51, 204, 0, 255])).get_pixel(0, 0).0, [27, 218, 0, 255]);
        // Half cured: halfway from the piece to its cure.
        assert_eq!(over([51, 204, 0, 255], cure(&one([51, 204, 0, 255])), 0.5), [39, 211, 0, 255]);
        // The dye over nothing is the dye, as the rect over a clear canvas.
        assert_eq!(dye(&one([0, 0, 0, 0]), Mode::Overlay, [10, 20, 30]).get_pixel(0, 0).0, [10, 20, 30, 255]);
    }
}
