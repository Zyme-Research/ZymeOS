//! Fill a folder with generated test pictures.
//!
//!     cargo run --release -p gallery --example gen_pictures -- <dir> <count>
//!
//! Each picture is a distinct two-colour gradient with a block pattern, in a
//! mix of portrait, landscape and square shapes and of JPEG, PNG and WebP
//! files, so a folder of any size can be made for testing and benchmarking
//! without anyone's real pictures.

use std::path::PathBuf;

use image::{Rgb, RgbImage};

/// A small deterministic generator (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + (self.next() % u64::from(hi - lo)) as u32
    }
}

fn hue(h: f32) -> [f32; 3] {
    let k = |n: f32| {
        let t = (n + h * 6.0) % 6.0;
        0.25 + 0.7 * (1.0 - (t.min(4.0 - t)).clamp(0.0, 1.0))
    };
    [k(5.0), k(3.0), k(1.0)]
}

fn picture(index: u32, rng: &mut Rng) -> RgbImage {
    let (width, height) = match index % 3 {
        0 => (1200, 1500),
        1 => (1600, 1000),
        _ => (1280, 1280),
    };
    let top = hue(rng.range(0, 1000) as f32 / 1000.0);
    let bottom = hue(rng.range(0, 1000) as f32 / 1000.0);
    let cells = rng.range(3, 9);
    let seed = rng.next();
    RgbImage::from_fn(width, height, |x, y| {
        let t = y as f32 / height as f32;
        let (cx, cy) = (x * cells / width, y * cells / height);
        let on = (seed >> ((cx + cy * cells) % 61)) & 1 == 1;
        let shade = if on { 1.0 } else { 0.72 };
        let border = x < 24 || y < 24 || x >= width - 24 || y >= height - 24;
        let channel = |c: usize| {
            let v = (top[c] * (1.0 - t) + bottom[c] * t) * shade;
            if border { 235 } else { (v * 255.0) as u8 }
        };
        Rgb([channel(0), channel(1), channel(2)])
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(dir), Some(count)) = (args.next(), args.next()) else {
        eprintln!("usage: gen_pictures <dir> <count>");
        std::process::exit(2);
    };
    let dir = PathBuf::from(dir);
    let Ok(count) = count.parse::<u32>() else {
        eprintln!("gen_pictures: <count> must be a number");
        std::process::exit(2);
    };
    if let Err(err) = std::fs::create_dir_all(&dir) {
        eprintln!("gen_pictures: could not create {}: {err}", dir.display());
        std::process::exit(1);
    }
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for index in 0..count {
        // Mostly JPEG, with a PNG and a WebP every ten, so all three decoders run.
        let extension = match index % 10 {
            3 => "png",
            7 => "webp",
            _ => "jpg",
        };
        let path = dir.join(format!("picture_{index:04}.{extension}"));
        if let Err(err) = picture(index, &mut rng).save(&path) {
            eprintln!("gen_pictures: could not write {}: {err}", path.display());
            std::process::exit(1);
        }
    }
    println!("wrote {count} pictures to {}", dir.display());
}
