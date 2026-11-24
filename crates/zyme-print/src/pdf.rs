//! The page handed to `lp`: a one-page PDF the size of the paper, the
//! picture on it where and as large as it's shown (`apps/print.md` §2).
//!
//! *A PDF rather than a picture file:* CUPS fits a picture file to the
//! printable area itself (its image filters scale and centre it), so the
//! place and size shown would be lost. A PDF page the paper's size, printed
//! with `print-scaling=none`, comes out as drawn. It's written here by hand,
//! five objects and one image, so no PDF library joins the build.
//!
//! The page is the paper as it goes through the printer, upright: a
//! landscape sheet's picture is turned a quarter turn anticlockwise onto
//! it, its top along the paper's left edge, as CUPS's own
//! `orientation-requested=4` turns a page. Only the part of the picture
//! on the sheet is written, resampled to the printer's resolution (never
//! up: a picture with fewer pixels is written as it is and the PDF scales
//! it), over white, the paper's colour.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use image::imageops::{self, FilterType};
use image::{GrayImage, Luma, Rgb, RgbImage, RgbaImage};

use crate::layout::{Orientation, Rect, Sheet};

/// Points in an inch: PDF's unit.
const POINTS: f64 = 72.0;

/// The picture as it goes onto the page: its pixels and where on the page,
/// in inches from the page's top-left corner.
#[derive(Debug)]
pub struct Placed {
    pub pixels: Pixels,
    pub at: Rect,
}

/// Pixels in colour, or grey for black and white.
#[derive(Debug)]
pub enum Pixels {
    Colour(RgbImage),
    Grey(GrayImage),
}

impl Pixels {
    pub fn size(&self) -> (u32, u32) {
        match self {
            Pixels::Colour(image) => image.dimensions(),
            Pixels::Grey(image) => image.dimensions(),
        }
    }
}

/// The page's size in inches, upright: the sheet turned back for landscape.
pub fn page_size(sheet: &Sheet) -> (f64, f64) {
    match sheet.orientation {
        Orientation::Portrait => (sheet.width, sheet.height),
        Orientation::Landscape => (sheet.height, sheet.width),
    }
}

/// The part of `picture` placed at `place` that's on `sheet`, at `dpi`,
/// over white, in grey when `grey`, turned onto the upright page. `None`
/// when none of it is on the sheet.
pub fn place(picture: &RgbaImage, place: &Rect, sheet: &Sheet, dpi: f64, grey: bool) -> Option<Placed> {
    let on = place.within(&sheet.bounds())?;
    let (w, h) = picture.dimensions();
    // Source pixels per inch, across and down (the same, unless rounding).
    let (sx, sy) = (f64::from(w) / place.width, f64::from(h) / place.height);
    let x0 = (((on.x - place.x) * sx).floor().max(0.0) as u32).min(w.saturating_sub(1));
    let y0 = (((on.y - place.y) * sy).floor().max(0.0) as u32).min(h.saturating_sub(1));
    let x1 = (((on.x + on.width - place.x) * sx).ceil() as u32).clamp(x0 + 1, w);
    let y1 = (((on.y + on.height - place.y) * sy).ceil() as u32).clamp(y0 + 1, h);
    // Exactly the inches those whole pixels cover; a sliver past the sheet's
    // edge is cut off by the page.
    let at = Rect {
        x: place.x + f64::from(x0) / sx,
        y: place.y + f64::from(y0) / sy,
        width: f64::from(x1 - x0) / sx,
        height: f64::from(y1 - y0) / sy,
    };
    let mut crop = imageops::crop_imm(picture, x0, y0, x1 - x0, y1 - y0).to_image();
    let want = ((at.width * dpi).round().max(1.0) as u32, (at.height * dpi).round().max(1.0) as u32);
    if want.0 < crop.width() && want.1 < crop.height() {
        crop = imageops::resize(&crop, want.0, want.1, FilterType::CatmullRom);
    }
    let (crop, at) = match sheet.orientation {
        Orientation::Portrait => (crop, at),
        // A point (x, y) on the landscape sheet is (y, W - x) on the
        // upright page, W the sheet's width.
        Orientation::Landscape => (
            imageops::rotate270(&crop),
            Rect { x: at.y, y: sheet.width - (at.x + at.width), width: at.height, height: at.width },
        ),
    };
    Some(Placed { pixels: on_white(&crop, grey), at })
}

/// The picture over white, its transparency gone.
fn on_white(picture: &RgbaImage, grey: bool) -> Pixels {
    let over = |value: u8, alpha: u8| {
        let a = u32::from(alpha);
        ((u32::from(value) * a + 255 * (255 - a) + 127) / 255) as u8
    };
    let rgb = RgbImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [r, g, b, a] = picture.get_pixel(x, y).0;
        Rgb([over(r, a), over(g, a), over(b, a)])
    });
    if grey {
        Pixels::Grey(GrayImage::from_fn(rgb.width(), rgb.height(), |x, y| {
            let [r, g, b] = rgb.get_pixel(x, y).0;
            // Rec. 709 luma, as a printer's own grey would weigh them.
            let luma = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
            Luma([luma.round().clamp(0.0, 255.0) as u8])
        }))
    } else {
        Pixels::Colour(rgb)
    }
}

/// A one-page PDF `page` inches (width, height), with `placed` on it.
pub fn write(page: (f64, f64), placed: Option<&Placed>) -> Vec<u8> {
    let (width, height) = (page.0 * POINTS, page.1 * POINTS);
    let mut pdf: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets: Vec<usize> = Vec::new();
    let mut object = |pdf: &mut Vec<u8>, body: &[u8]| {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };
    object(&mut pdf, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut pdf, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    let resources = if placed.is_some() { "/Resources << /XObject << /Im0 5 0 R >> >> " } else { "" };
    object(
        &mut pdf,
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] {resources}/Contents 4 0 R >>",
            n(width),
            n(height)
        )
        .as_bytes(),
    );
    // The image is drawn into its rectangle: PDF measures up from the
    // bottom-left corner, the sheet down from the top-left.
    let contents = placed.map_or_else(String::new, |placed| {
        let at = &placed.at;
        format!(
            "q {} 0 0 {} {} {} cm /Im0 Do Q",
            n(at.width * POINTS),
            n(at.height * POINTS),
            n(at.x * POINTS),
            n((page.1 - at.y - at.height) * POINTS)
        )
    });
    object(&mut pdf, &stream(&format!("<< /Length {} >>", contents.len()), contents.as_bytes()));
    if let Some(placed) = placed {
        let (w, h) = placed.pixels.size();
        let (space, raw) = match &placed.pixels {
            Pixels::Colour(image) => ("DeviceRGB", image.as_raw()),
            Pixels::Grey(image) => ("DeviceGray", image.as_raw()),
        };
        let packed = deflate(raw);
        let head = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{space} /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>",
            packed.len()
        );
        object(&mut pdf, &stream(&head, &packed));
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for offset in &offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes(),
    );
    pdf
}

/// A stream object's body: its dictionary, then the bytes.
fn stream(head: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = format!("{head}\nstream\n").into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\nendstream");
    body
}

fn deflate(raw: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing into a Vec can't fail.
    let _ = encoder.write_all(raw);
    encoder.finish().unwrap_or_default()
}

/// A number as PDF writes it: up to three places, no trailing zeros.
fn n(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use flate2::read::ZlibDecoder;
    use image::Rgba;

    use super::*;
    use crate::layout::{self, Orientation};

    fn letter(orientation: Orientation) -> Sheet {
        Sheet::new(&layout::paper("Letter").expect("Letter"), orientation)
    }

    fn text(pdf: &[u8]) -> String {
        String::from_utf8_lossy(pdf).into_owned()
    }

    #[test]
    fn numbers_are_written_short() {
        assert_eq!(n(612.0), "612");
        assert_eq!(n(72.5), "72.5");
        assert_eq!(n(1.0 / 3.0), "0.333");
        assert_eq!(n(-0.0001), "0");
    }

    #[test]
    fn a_picture_on_letter_is_drawn_where_it_was_placed() {
        let sheet = letter(Orientation::Portrait);
        // 4 × 6 in at (1, 1): from the bottom, 11 - 1 - 6 = 4 in.
        let picture = RgbaImage::from_pixel(400, 600, Rgba([200, 10, 10, 255]));
        let at = Rect { x: 1.0, y: 1.0, width: 4.0, height: 6.0 };
        let placed = place(&picture, &at, &sheet, 300.0, false).expect("on the sheet");
        assert_eq!(placed.pixels.size(), (400, 600), "never resampled up");
        let pdf = text(&write(page_size(&sheet), Some(&placed)));
        assert!(pdf.starts_with("%PDF-1.4"));
        assert!(pdf.contains("/MediaBox [0 0 612 792]"), "{pdf}");
        assert!(pdf.contains("q 288 0 0 432 72 288 cm /Im0 Do Q"), "{pdf}");
        assert!(pdf.contains("/Width 400 /Height 600 /ColorSpace /DeviceRGB"));
        assert!(pdf.ends_with("%%EOF\n"));
    }

    #[test]
    fn the_xref_points_at_each_object() {
        let sheet = letter(Orientation::Portrait);
        let picture = RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 255]));
        let placed = place(&picture, &Rect { x: 1.0, y: 1.0, width: 1.0, height: 1.0 }, &sheet, 300.0, false);
        let pdf = write(page_size(&sheet), placed.as_ref());
        let find = |needle: &[u8]| pdf.windows(needle.len()).rposition(|w| w == needle).expect("found");
        let tail = text(&pdf[find(b"startxref\n") + 10..]);
        let xref: usize = tail.lines().next().and_then(|line| line.parse().ok()).expect("startxref");
        let table = text(&pdf[xref..]);
        assert!(table.starts_with("xref\n0 6\n"));
        for (index, line) in table.lines().skip(3).take(5).enumerate() {
            let offset: usize = line[..10].parse().expect("offset");
            assert!(pdf[offset..].starts_with(format!("{} 0 obj", index + 1).as_bytes()), "object {}", index + 1);
        }
    }

    #[test]
    fn a_large_picture_is_resampled_to_the_printers_resolution() {
        let sheet = letter(Orientation::Portrait);
        let picture = RgbaImage::from_pixel(2400, 1200, Rgba([0, 0, 0, 255]));
        let at = Rect { x: 0.25, y: 0.25, width: 4.0, height: 2.0 };
        let placed = place(&picture, &at, &sheet, 300.0, false).expect("on the sheet");
        assert_eq!(placed.pixels.size(), (1200, 600));
        assert_eq!(placed.at, at);
    }

    #[test]
    fn only_the_part_on_the_sheet_is_written_at_the_same_scale() {
        let sheet = letter(Orientation::Portrait);
        // 10 in wide at 100 per inch, its left 1 in off the sheet.
        let picture = RgbaImage::from_pixel(1000, 500, Rgba([0, 0, 0, 255]));
        let at = Rect { x: -1.0, y: 0.0, width: 10.0, height: 5.0 };
        let placed = place(&picture, &at, &sheet, 300.0, false).expect("on the sheet");
        // From the sheet's left edge to its right, 8.5 in: 850 pixels.
        assert_eq!(placed.pixels.size(), (850, 500));
        assert!((placed.at.x).abs() < 1e-9 && (placed.at.width - 8.5).abs() < 1e-9);
        assert!(place(&picture, &Rect { x: 9.0, ..at }, &sheet, 300.0, false).is_none(), "off the sheet");
    }

    #[test]
    fn a_landscape_sheet_is_turned_onto_the_upright_page() {
        let sheet = letter(Orientation::Landscape);
        // 2 × 1 in, 1 in from the landscape sheet's left and 0.5 in down.
        let mut picture = RgbaImage::from_pixel(200, 100, Rgba([255, 255, 255, 255]));
        picture.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        let at = Rect { x: 1.0, y: 0.5, width: 2.0, height: 1.0 };
        let placed = place(&picture, &at, &sheet, 300.0, true).expect("on the sheet");
        assert_eq!(page_size(&sheet), (8.5, 11.0));
        // Turned: 1 in across, 2 in down; 0.5 in from the page's left, and
        // its right end 1 in from the page's bottom.
        assert_eq!(placed.at, Rect { x: 0.5, y: 8.0, width: 1.0, height: 2.0 });
        let Pixels::Grey(grey) = &placed.pixels else { panic!("grey") };
        assert_eq!(grey.dimensions(), (100, 200));
        // The picture's top-left corner is now its bottom-left.
        assert_eq!(grey.get_pixel(0, 199).0, [0]);
        assert_eq!(grey.get_pixel(0, 0).0, [255]);
        let pdf = text(&write(page_size(&sheet), Some(&placed)));
        assert!(pdf.contains("/MediaBox [0 0 612 792]"));
        assert!(pdf.contains("q 72 0 0 144 36 72 cm /Im0 Do Q"), "{pdf}");
        assert!(pdf.contains("/ColorSpace /DeviceGray"));
    }

    #[test]
    fn transparency_prints_as_paper_and_the_pixels_survive_the_packing() {
        let sheet = letter(Orientation::Portrait);
        let picture = RgbaImage::from_pixel(2, 1, Rgba([0, 0, 0, 0]));
        let placed = place(&picture, &Rect { x: 1.0, y: 1.0, width: 2.0, height: 1.0 }, &sheet, 300.0, false)
            .expect("on the sheet");
        let pdf = write(page_size(&sheet), Some(&placed));
        let start = pdf.windows(8).rposition(|w| w == b"\nstream\n").expect("stream") + 8;
        let mut unpacked = Vec::new();
        ZlibDecoder::new(&pdf[start..]).read_to_end(&mut unpacked).expect("inflate");
        assert_eq!(unpacked, [255; 6]);
    }

    #[test]
    fn an_empty_sheet_is_a_blank_page() {
        let pdf = text(&write((8.5, 11.0), None));
        assert!(pdf.contains("/MediaBox [0 0 612 792] /Contents 4 0 R"));
        assert!(!pdf.contains("/XObject"));
        assert!(pdf.contains("xref\n0 5\n"));
    }
}
