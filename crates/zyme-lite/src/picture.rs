//! The pictures: read, fitted to the model's square, mixed 50/50, and two
//! drawn from a folder. blendbench's `make_blend`, in Rust.

use std::path::{Path, PathBuf};

use image::RgbImage;
use image::imageops::{self, FilterType};

use crate::Error;

/// The side the model works at: 512, SD 1.5's own.
pub const SIDE: u32 = 512;

/// Reads a picture as RGB: a raster (PNG, JPEG, WebP), or a `.zyme` piece
/// flattened. Alpha is dropped, as Pillow's `convert("RGB")` drops it.
pub fn read(path: &Path) -> Result<RgbImage, Error> {
    let failed = |reason: String| Error::Picture(format!("can't read {}: {reason}", path.display()));
    if zyme_io::is_piece(path) {
        let doc = zyme_format::load(path).map_err(|e| failed(e.to_string()))?;
        return Ok(image::DynamicImage::ImageRgba8(zyme_format::flatten(&doc)).to_rgb8());
    }
    image::open(path).map(|image| image.to_rgb8()).map_err(|e| failed(e.to_string()))
}

/// `image` cut to a centred square and resampled to `side` × `side` with
/// Lanczos, as Pillow's `ImageOps.fit(image, (side, side), LANCZOS)`.
pub fn fit(image: &RgbImage, side: u32) -> RgbImage {
    let (w, h) = image.dimensions();
    let square = w.min(h);
    let cropped = imageops::crop_imm(image, (w - square) / 2, (h - square) / 2, square, square).to_image();
    if square == side {
        return cropped;
    }
    imageops::resize(&cropped, side, side, FilterType::Lanczos3)
}

/// `a` and `b` mixed half and half, pixel by pixel: Pillow's
/// `Image.blend(a, b, 0.5)`, truncating as it does. Both must be one size.
pub fn mix(a: &RgbImage, b: &RgbImage) -> Result<RgbImage, Error> {
    if a.dimensions() != b.dimensions() {
        return Err(Error::Picture(format!("can't mix {:?} with {:?}", a.dimensions(), b.dimensions())));
    }
    let mut out = a.clone();
    for (o, &q) in out.iter_mut().zip(b.iter()) {
        let p = f32::from(*o);
        *o = (p + 0.5 * (f32::from(q) - p)) as u8;
    }
    Ok(out)
}

/// Two different pictures drawn at random from `folder` (subfolders in
/// `skip` left out, as an app's input is drawn), through `draw`, so a
/// session doesn't repeat until it has drawn them all.
pub fn draw_pair(folder: &Path, skip: &[PathBuf], draw: &mut zyme_io::Draw) -> Result<(PathBuf, PathBuf), Error> {
    let failed = |e: std::io::Error| Error::io(folder, e);
    let too_few = || Error::Picture(format!("{} needs two pictures to blend", folder.display()));
    let first = draw.draw(folder, skip).map_err(failed)?.ok_or_else(too_few)?.path;
    let second = draw.draw(folder, skip).map_err(failed)?.ok_or_else(too_few)?.path;
    if first == second {
        return Err(too_few());
    }
    Ok((first, second))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-lite-picture-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    #[test]
    fn mixes_half_and_half_truncating_as_pillow() -> Result<(), Error> {
        let a = RgbImage::from_pixel(1, 1, Rgb([0, 1, 255]));
        let b = RgbImage::from_pixel(1, 1, Rgb([255, 2, 0]));
        // 127.5 → 127, 1.5 → 1, 127.5 → 127.
        assert_eq!(mix(&a, &b)?.get_pixel(0, 0), &Rgb([127, 1, 127]));
        assert!(mix(&a, &RgbImage::new(2, 1)).is_err());
        Ok(())
    }

    #[test]
    fn fits_the_centre_square() {
        // A wide picture: left third red, middle green, right third blue.
        let wide = RgbImage::from_fn(300, 100, |x, _| match x {
            0..100 => Rgb([255, 0, 0]),
            100..200 => Rgb([0, 255, 0]),
            _ => Rgb([0, 0, 255]),
        });
        let fitted = fit(&wide, 100);
        assert_eq!(fitted.dimensions(), (100, 100));
        assert!(fitted.pixels().all(|pixel| *pixel == Rgb([0, 255, 0])));
        // A tall one resampled down keeps its middle.
        let tall =
            RgbImage::from_fn(64, 256, |_, y| if (96..160).contains(&y) { Rgb([9, 9, 9]) } else { Rgb([200, 0, 0]) });
        let fitted = fit(&tall, 16);
        assert_eq!(fitted.dimensions(), (16, 16));
        assert_eq!(fitted.get_pixel(8, 8), &Rgb([9, 9, 9]));
    }

    #[test]
    fn draws_two_different_pictures() -> Result<(), Error> {
        let dir = scratch("draw");
        for name in ["a.png", "b.png", "c.png"] {
            RgbImage::new(4, 4).save(dir.join(name)).expect("picture");
        }
        let mut draw = zyme_io::Draw::new();
        for _ in 0..5 {
            let (a, b) = draw_pair(&dir, &[], &mut draw)?;
            assert_ne!(a, b);
        }
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn one_picture_is_not_enough() {
        let dir = scratch("one");
        RgbImage::new(4, 4).save(dir.join("only.png")).expect("picture");
        assert!(matches!(draw_pair(&dir, &[], &mut zyme_io::Draw::new()), Err(Error::Picture(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_a_picture_as_rgb() -> Result<(), Error> {
        let dir = scratch("read");
        let path = dir.join("p.png");
        image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 0])).save(&path).expect("picture");
        assert_eq!(read(&path)?.get_pixel(1, 1), &Rgb([10, 20, 30]));
        assert!(read(&dir.join("none.png")).is_err());
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
