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
///
/// *By content, not by name:* a raster's kind is read from its first bytes,
/// so a JPEG named `.png` opens; only a name with no kind in its bytes
/// falls back to its extension. A file that is no picture is an
/// [`Error::Picture`].
pub fn read(path: &Path) -> Result<RgbImage, Error> {
    let failed = |reason: String| Error::Picture(format!("can't read {}: {reason}", path.display()));
    if zyme_io::is_piece(path) {
        let doc = zyme_format::load(path).map_err(|e| failed(e.to_string()))?;
        return Ok(image::DynamicImage::ImageRgba8(zyme_format::flatten(&doc)).to_rgb8());
    }
    let reader = image::ImageReader::open(path).map_err(|e| failed(e.to_string()))?;
    let reader = reader.with_guessed_format().map_err(|e| failed(e.to_string()))?;
    reader.decode().map(|image| image.to_rgb8()).map_err(|e| failed(e.to_string()))
}

/// Two pictures from an input folder, kept from one draw to the next: the
/// app's Start ([404]). Each is drawn through [`zyme_io::Draw`] (a session
/// sees every picture before any comes round again) and read at once; a
/// file that is no picture is passed over and the draw goes on.
#[derive(Default)]
pub struct Picker {
    draw: zyme_io::Draw,
}

/// Two pictures drawn and read, and the files passed over on the way.
#[derive(Debug)]
pub struct Pair {
    pub a: (PathBuf, RgbImage),
    pub b: (PathBuf, RgbImage),
    pub skipped: Vec<PathBuf>,
}

impl Picker {
    pub fn new() -> Picker {
        Picker::default()
    }

    /// Two different pictures from `folder` (subfolders in `skip` left out).
    /// Fewer than two that read, after every file in the folder has been
    /// tried, is an [`Error::Picture`] that says so.
    pub fn pair(&mut self, folder: &Path, skip: &[PathBuf]) -> Result<Pair, Error> {
        let too_few = || {
            Error::Picture(format!("{} has fewer than two pictures: Zyme Lite needs two to blend", folder.display()))
        };
        let failed = |e: std::io::Error| Error::io(folder, e);
        let files = zyme_io::images(folder, skip).map_err(failed)?.len();
        if files < 2 {
            return Err(too_few());
        }
        // A draw goes through every file before any comes round again, so
        // two rounds' worth of draws has met each file at least once.
        let (mut got, mut skipped): (Vec<(PathBuf, RgbImage)>, Vec<PathBuf>) = (Vec::new(), Vec::new());
        for _ in 0..2 * files {
            let Some(drawn) = self.draw.draw(folder, skip).map_err(failed)? else { break };
            if got.iter().any(|(path, _)| *path == drawn.path) || skipped.contains(&drawn.path) {
                continue;
            }
            match read(&drawn.path) {
                Ok(picture) => got.push((drawn.path, picture)),
                Err(_) => skipped.push(drawn.path),
            }
            if got.len() == 2 {
                break;
            }
        }
        let b = got.pop().ok_or_else(too_few)?;
        let a = got.pop().ok_or_else(too_few)?;
        Ok(Pair { a, b, skipped })
    }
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
    fn a_picture_with_the_wrong_extension_is_read_by_its_content() -> Result<(), Error> {
        let dir = scratch("content");
        // A JPEG named .png: the extension said PNG, and "Invalid PNG signature".
        let jpeg = dir.join("photo.png");
        RgbImage::from_pixel(8, 8, Rgb([200, 100, 50]))
            .save_with_format(&jpeg, image::ImageFormat::Jpeg)
            .expect("jpeg");
        let picture = read(&jpeg)?;
        assert_eq!(picture.dimensions(), (8, 8));
        let pixel = picture.get_pixel(4, 4);
        assert!(pixel.0.iter().zip([200u8, 100, 50]).all(|(&got, want)| got.abs_diff(want) < 8), "{pixel:?}");
        // A file that is no picture, whatever its name, is refused.
        let text = dir.join("notes.jpg");
        fs::write(&text, b"not a picture at all").expect("file");
        assert!(matches!(read(&text), Err(Error::Picture(_))));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn the_picker_draws_two_and_passes_over_what_is_no_picture() -> Result<(), Error> {
        let dir = scratch("picker");
        RgbImage::new(4, 4).save(dir.join("a.png")).expect("picture");
        RgbImage::new(4, 4).save_with_format(dir.join("b.webp.jpg"), image::ImageFormat::Png).expect("picture");
        fs::write(dir.join("broken.png"), b"no picture").expect("file");
        let mut picker = Picker::new();
        let mut passed_over = 0;
        for _ in 0..6 {
            let pair = picker.pair(&dir, &[])?;
            assert_ne!(pair.a.0, pair.b.0);
            assert!(pair.skipped.iter().all(|path| path.ends_with("broken.png")));
            passed_over += pair.skipped.len();
        }
        assert!(passed_over > 0, "the broken file was drawn and passed over");
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn fewer_than_two_pictures_is_said_in_words() {
        let dir = scratch("few");
        let said = |dir: &Path| match Picker::new().pair(dir, &[]) {
            Err(Error::Picture(said)) => said,
            other => panic!("not refused: {other:?}"),
        };
        assert!(said(&dir).contains("fewer than two pictures"), "empty");
        RgbImage::new(4, 4).save(dir.join("only.png")).expect("picture");
        assert!(said(&dir).contains("fewer than two pictures"), "one");
        // Two files, one of them no picture: still fewer than two.
        fs::write(dir.join("broken.jpg"), b"no picture").expect("file");
        assert!(said(&dir).contains("needs two to blend"));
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
