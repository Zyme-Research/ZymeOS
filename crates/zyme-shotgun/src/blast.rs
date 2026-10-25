//! The blast itself, with no window: where the holes land, what each one
//! crops, and how the crops are named and written. Everything a blast lays
//! out comes from its seed, so the holes on screen and the files exported
//! are the same shot.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::imageops::{self, FilterType};
use image::RgbaImage;

/// The count slider's range and where it starts.
pub const MAX_COUNT: u32 = 64;
pub const COUNT: u32 = 12;

/// The hole sizes it starts at, as percentages of the image's short side.
pub const MIN_SIZE: f32 = 10.0;
pub const MAX_SIZE: f32 = 35.0;

/// The sizes a crop can be exported at, square, and the one it starts at.
pub const SIZES: [u32; 3] = [512, 1024, 2048];
pub const SIZE: u32 = 1024;

/// How often an aimed hole that would leave the image is drawn again
/// before it's pushed back inside.
const RETRIES: u32 = 8;

/// One bullet hole: a square in image pixels, never rotated, always wholly
/// inside the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hole {
    pub x: u32,
    pub y: u32,
    pub side: u32,
}

/// How a blast is fired.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    /// How many holes, 1–[`MAX_COUNT`].
    pub count: u32,
    /// The smallest and largest hole, as percentages of the short side.
    /// Either way round: the smaller is the smallest.
    pub min_size: f32,
    pub max_size: f32,
    /// Where the blast is aimed, in image pixels, or `None` to scatter the
    /// holes uniformly over the whole image.
    pub at: Option<(f32, f32)>,
    /// How tight an aimed blast is, 0 (wide) to 1 (tight).
    pub choke: f32,
}

impl Default for Aim {
    fn default() -> Self {
        Aim { count: COUNT, min_size: MIN_SIZE, max_size: MAX_SIZE, at: None, choke: 0.5 }
    }
}

/// The spread of an aimed blast: the standard deviation of a hole's
/// centre around the point, in pixels. Choke 0 spreads half the short side,
/// choke 1 a twentieth.
pub fn spread(short: f32, choke: f32) -> f32 {
    short * (0.5 - 0.45 * choke.clamp(0.0, 1.0))
}

/// Fires at an image `width` × `height`: the holes, from `seed`. The same
/// image, aim and seed always lay the same holes.
pub fn fire(width: u32, height: u32, aim: &Aim, seed: u64) -> Vec<Hole> {
    let short = width.min(height);
    if short == 0 {
        return Vec::new();
    }
    let mut rng = fastrand::Rng::with_seed(seed);
    let (low, high) = {
        let (a, b) = (aim.min_size.clamp(0.0, 100.0), aim.max_size.clamp(0.0, 100.0));
        (a.min(b), a.max(b))
    };
    (0..aim.count.clamp(1, MAX_COUNT))
        .map(|_| {
            let percent = low + (high - low) * rng.f32();
            let side = ((percent / 100.0 * short as f32).round() as u32).clamp(1, short);
            let (room_x, room_y) = (width - side, height - side);
            let (x, y) = match aim.at {
                None => (rng.u32(..=room_x), rng.u32(..=room_y)),
                Some((ax, ay)) => {
                    let sigma = spread(short as f32, aim.choke);
                    let half = side as f32 / 2.0;
                    let mut corner = (0.0, 0.0);
                    for _ in 0..RETRIES {
                        let (dx, dy) = gaussian(&mut rng);
                        corner = (ax + dx * sigma - half, ay + dy * sigma - half);
                        if (0.0..=room_x as f32).contains(&corner.0) && (0.0..=room_y as f32).contains(&corner.1) {
                            break;
                        }
                    }
                    // Still outside after the retries: pushed back in.
                    (corner.0.round().clamp(0.0, room_x as f32) as u32, corner.1.round().clamp(0.0, room_y as f32) as u32)
                }
            };
            Hole { x, y, side }
        })
        .collect()
}

/// Two independent standard normal numbers (Box–Muller).
fn gaussian(rng: &mut fastrand::Rng) -> (f32, f32) {
    // 1 - f32() is in (0, 1], so the log is finite.
    let radius = (-2.0 * (1.0 - rng.f32()).ln()).sqrt();
    let angle = std::f32::consts::TAU * rng.f32();
    (radius * angle.cos(), radius * angle.sin())
}

/// What one hole cuts out of `image`, resampled to `size` × `size`.
pub fn crop(image: &RgbaImage, hole: Hole, size: u32) -> RgbaImage {
    let cut = imageops::crop_imm(image, hole.x, hole.y, hole.side, hole.side).to_image();
    if cut.width() == size {
        return cut;
    }
    imageops::resize(&cut, size, size, FilterType::CatmullRom)
}

/// Writes every hole's crop of `image` into `folder` as a PNG, `size`
/// square, named `<source>-<stamp>-NN.png` so a blast's crops sort
/// together and in order. A stamp already taken in the folder (two blasts
/// in one second) gets `-2`, `-3`… after it. Returns the files written.
pub fn export(image: &RgbaImage, holes: &[Hole], size: u32, folder: &Path, source: &str, stamp: &str) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let mut stamp = stamp.to_owned();
    let taken = |stamp: &str| (1..=holes.len()).any(|n| folder.join(name(source, stamp, n)).exists());
    if taken(&stamp) {
        let base = stamp.clone();
        let mut n = 2;
        while taken(&format!("{base}-{n}")) {
            n += 1;
        }
        stamp = format!("{base}-{n}");
    }
    holes
        .iter()
        .enumerate()
        .map(|(index, &hole)| {
            let path = folder.join(name(source, &stamp, index + 1));
            crop(image, hole, size).save_with_format(&path, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            Ok(path)
        })
        .collect()
}

/// One crop's file name: the hole's number from 01.
fn name(source: &str, stamp: &str, number: usize) -> String {
    format!("{source}-{stamp}-{number:02}.png")
}

/// Now as a stamp for file names, `YYYYMMDD-HHMMSS`, in UTC.
pub fn stamp_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    stamp(secs)
}

/// `secs` since the Unix epoch as `YYYYMMDD-HHMMSS`, in UTC.
pub fn stamp(secs: u64) -> String {
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (year, month, day) = civil(days as i64);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Days since 1970-01-01 as a proleptic Gregorian date (Howard Hinnant's
/// `civil_from_days`).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}
