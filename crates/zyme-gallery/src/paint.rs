//! What the overlay draws, as a list of quads ([383]): axis-aligned
//! rectangles in window pixels, each a vertical blend of two colours times a
//! patch of the coverage atlas (its white block for a solid). The frame,
//! the bar, the menus and the type are all built from them by [`Painter`],
//! once per change; the GPU draws them in one pass over the room, and
//! [`rasterise`] draws the same list on the CPU, which is how the tests
//! compare Gallery's frame with `AppWindow`'s without a GPU.

use crate::atlas::{self, Atlas, Fonts, Shape, Slot, TextStyle};
use crate::palette::Rgba;

/// One rectangle of the overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// Left, top, right, bottom, in window pixels.
    pub rect: [f32; 4],
    /// The same corners in atlas pixels.
    pub uv: [f32; 4],
    /// The colour along its top edge and along its bottom edge.
    pub top: Rgba,
    pub bottom: Rgba,
}

/// Steps of horizontal glyph placement within a pixel.
pub const SUBPIXEL: f32 = 4.0;

/// The white block every solid samples.
const WHITE: [f32; 4] = [0.5, 0.5, 1.5, 1.5];

/// Builds the overlay's quads, rasterising what the atlas lacks.
pub struct Painter<'a> {
    pub fonts: &'a Fonts,
    pub atlas: &'a mut Atlas,
    pub quads: Vec<Quad>,
    /// Window pixels per logical pixel.
    pub scale: f32,
}

/// A vertical gradient of up to three stops (0, `middle_at`, 1) over a span
/// of window rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gradient {
    pub y0: f32,
    pub y1: f32,
    pub top: Rgba,
    pub middle: Rgba,
    pub bottom: Rgba,
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

impl Gradient {
    /// The colour at row `y`.
    pub fn at(&self, y: f32) -> Rgba {
        let t = ((y - self.y0) / (self.y1 - self.y0).max(1e-6)).clamp(0.0, 1.0);
        if t < 0.5 {
            mix(self.top, self.middle, t * 2.0)
        } else {
            mix(self.middle, self.bottom, t * 2.0 - 1.0)
        }
    }

    fn middle_y(&self) -> f32 {
        (self.y0 + self.y1) / 2.0
    }
}

impl Painter<'_> {
    /// `v` logical pixels in window pixels, whole.
    pub fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    /// A line's width: a whole window pixel at least.
    pub fn hairline(&self) -> f32 {
        self.scale.round().max(1.0)
    }

    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, colour: Rgba) {
        self.blend(x0, y0, x1, y1, colour, colour);
    }

    /// A rectangle blending from `top` to `bottom` down its height.
    pub fn blend(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, top: Rgba, bottom: Rgba) {
        if x1 <= x0 || y1 <= y0 || (top[3] <= 0.0 && bottom[3] <= 0.0) {
            return;
        }
        self.quads.push(Quad {
            rect: [x0, y0, x1, y1],
            uv: WHITE,
            top,
            bottom,
        });
    }

    /// A rectangle in `gradient`, split at its middle stop.
    pub fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, gradient: &Gradient) {
        let middle = gradient.middle_y();
        if y0 < middle && middle < y1 {
            self.blend(x0, y0, x1, middle, gradient.at(y0), gradient.middle);
            self.blend(x0, middle, x1, y1, gradient.middle, gradient.at(y1));
        } else {
            self.blend(x0, y0, x1, y1, gradient.at(y0), gradient.at(y1));
        }
    }

    /// An atlas patch at `(x, y)`, `flip`ped left-right and/or top-bottom,
    /// coloured `top` to `bottom`.
    fn patch(&mut self, slot: Slot, x: f32, y: f32, flip: (bool, bool), top: Rgba, bottom: Rgba) {
        let (u0, v0) = (slot.x as f32, slot.y as f32);
        let (u1, v1) = (u0 + slot.width as f32, v0 + slot.height as f32);
        let (u0, u1) = if flip.0 { (u1, u0) } else { (u0, u1) };
        let (v0, v1) = if flip.1 { (v1, v0) } else { (v0, v1) };
        self.quads.push(Quad {
            rect: [x, y, x + slot.width as f32, y + slot.height as f32],
            uv: [u0, v0, u1, v1],
            top,
            bottom,
        });
    }

    /// A shape from the atlas with its top-left at `(x, y)`.
    pub fn shape(&mut self, shape: Shape, x: f32, y: f32, colour: Rgba) {
        if let Some(slot) = self.atlas.shape(shape, self.scale) {
            self.patch(slot, x.round(), y.round(), (false, false), colour, colour);
        }
    }

    /// A rectangle with rounded corners of `radius` logical pixels, filled
    /// in `fill` (a gradient over its rows, or one colour).
    pub fn rounded(&mut self, rect: [f32; 4], radius: f32, fill: &Gradient) {
        let [x0, y0, x1, y1] = rect;
        let r = self.px(radius);
        if r <= 0.0 {
            self.gradient(x0, y0, x1, y1, fill);
            return;
        }
        self.gradient(x0 + r, y0, x1 - r, y1, fill);
        self.gradient(x0, y0 + r, x0 + r, y1 - r, fill);
        self.gradient(x1 - r, y0 + r, x1, y1 - r, fill);
        self.corners(rect, Shape::Corner(radius as u8), fill);
    }

    /// The 1px border of a rectangle with rounded corners.
    pub fn rounded_border(&mut self, rect: [f32; 4], radius: f32, colour: Rgba) {
        let [x0, y0, x1, y1] = rect;
        let r = self.px(radius);
        let w = self.hairline();
        self.rect(x0 + r, y0, x1 - r, y0 + w, colour);
        self.rect(x0 + r, y1 - w, x1 - r, y1, colour);
        self.rect(x0, y0 + r, x0 + w, y1 - r, colour);
        self.rect(x1 - w, y0 + r, x1, y1 - r, colour);
        if r > 0.0 {
            let flat = Gradient {
                y0,
                y1,
                top: colour,
                middle: colour,
                bottom: colour,
            };
            self.corners(rect, Shape::Ring(radius as u8), &flat);
        }
    }

    /// `shape`, a top-left quarter, in each corner of `rect`.
    fn corners(&mut self, rect: [f32; 4], shape: Shape, fill: &Gradient) {
        let [x0, y0, x1, y1] = rect;
        let Some(slot) = self.atlas.shape(shape, self.scale) else {
            return;
        };
        let (w, h) = (slot.width as f32, slot.height as f32);
        for (x, y, flip) in [
            (x0, y0, (false, false)),
            (x1 - w, y0, (true, false)),
            (x0, y1 - h, (false, true)),
            (x1 - w, y1 - h, (true, true)),
        ] {
            self.patch(slot, x, y, flip, fill.at(y), fill.at(y + h));
        }
    }

    /// A flat colour as a gradient.
    pub fn flat(colour: Rgba) -> Gradient {
        Gradient {
            y0: 0.0,
            y1: 1.0,
            top: colour,
            middle: colour,
            bottom: colour,
        }
    }

    /// Text on one line, its pen starting at `x` on the baseline `y`.
    /// Returns where the pen ends.
    pub fn text(
        &mut self,
        style: TextStyle,
        text: &str,
        x: f32,
        baseline: f32,
        colour: Rgba,
    ) -> f32 {
        let (placed, advance) = atlas::layout(self.fonts, style, text);
        let baseline = baseline.round();
        for glyph in placed {
            let at = x + glyph.x;
            let whole = at.floor();
            let sub = ((at - whole) * SUBPIXEL).round() as u8;
            let (whole, sub) = if f32::from(sub) == SUBPIXEL {
                (whole + 1.0, 0)
            } else {
                (whole, sub)
            };
            if let Some(slot) =
                self.atlas
                    .glyph(self.fonts, style.face, glyph.glyph, style.size, sub)
            {
                let (gx, gy) = (whole + slot.left as f32, baseline + slot.top as f32);
                self.patch(slot, gx, gy, (false, false), colour, colour);
            }
        }
        x + advance
    }

    /// The baseline that centres one line of `style` in the rows `y0..y1`,
    /// as Slint's `vertical-alignment: center` does.
    pub fn centre_line(&self, style: TextStyle, y0: f32, y1: f32) -> f32 {
        let (ascent, descent, _) = atlas::metrics(self.fonts, style);
        (y0 + (y1 - y0 - (ascent + descent)) / 2.0 + ascent).round()
    }

    pub fn width(&self, style: TextStyle, text: &str) -> f32 {
        atlas::width(self.fonts, style, text)
    }

    /// A drop shadow `blur` logical pixels wide round `rect`, as a few
    /// stacked rings fading out: cheap, and close to Slint's at a glance.
    pub fn shadow(&mut self, rect: [f32; 4], blur: f32, colour: Rgba) {
        let steps = 4;
        let [x0, y0, x1, y1] = rect;
        for step in (1..=steps).rev() {
            let grow = self.px(blur * step as f32 / steps as f32 / 2.0);
            let alpha = colour[3] * 0.35 / steps as f32;
            let c = [colour[0], colour[1], colour[2], alpha];
            self.rect(
                x0 - grow,
                y0 - grow + self.px(2.0),
                x1 + grow,
                y1 + grow + self.px(2.0),
                c,
            );
        }
    }
}

/// Draws `quads` over `pixels` (RGBA8, `width` × `height`, straight alpha)
/// as the GPU does: a pixel is covered when its centre is inside a quad,
/// colours blend down the quad, the atlas is sampled at the nearest texel,
/// and each quad is blended over what's there.
#[cfg(test)]
pub fn rasterise(quads: &[Quad], atlas: &Atlas, pixels: &mut [u8], width: u32, height: u32) {
    for quad in quads {
        let [x0, y0, x1, y1] = quad.rect;
        let [u0, v0, u1, v1] = quad.uv;
        let (left, right) = (
            x0.max(0.0).round() as u32,
            x1.min(width as f32).round() as u32,
        );
        let (top, bottom) = (
            y0.max(0.0).round() as u32,
            y1.min(height as f32).round() as u32,
        );
        for py in top..bottom {
            let ty = (py as f32 + 0.5 - y0) / (y1 - y0);
            let v = (v0 + ty * (v1 - v0))
                .floor()
                .clamp(0.0, (atlas::SIZE - 1) as f32) as u32;
            let colour = mix(quad.top, quad.bottom, ty);
            for px in left..right {
                let tx = (px as f32 + 0.5 - x0) / (x1 - x0);
                let u = (u0 + tx * (u1 - u0))
                    .floor()
                    .clamp(0.0, (atlas::SIZE - 1) as f32) as u32;
                let coverage = f32::from(atlas.pixels[(v * atlas::SIZE + u) as usize]) / 255.0;
                let a = colour[3] * coverage;
                let at = ((py * width + px) * 4) as usize;
                for c in 0..3 {
                    let dst = f32::from(pixels[at + c]) / 255.0;
                    pixels[at + c] = ((colour[c] * a + dst * (1.0 - a)) * 255.0).round() as u8;
                }
                let dst = f32::from(pixels[at + 3]) / 255.0;
                pixels[at + 3] = ((a + dst * (1.0 - a)) * 255.0).round() as u8;
            }
        }
    }
}
