//! Canvas sizes, Z's (`apps/z.md` §2: any size, Photoshop's way) and
//! Promise's ([223], chosen once at New): the size sheet's presets and
//! limits, a typed size read, and the sizes New made lately ([248]): the
//! five most recent, newest first, one list for every app with a New sheet,
//! kept in `<config>/zyme/canvas.json` beside `io.json` (which holds only
//! folders; `zyme_io::settings`) under `recent`. New opens on the newest
//! and offers the rest. Each app's window draws the sheet with
//! `@zyme/controls.slint`'s `ZSizeSheet`.
//!
//! The limits are the sheet's: 64 to 8192 px a side. `.zyme` refuses
//! nothing bigger, and neither does the canvas.

use std::io;
use std::path::{Path, PathBuf};

use zyme_io::settings::{self, Value};

/// The smallest and largest side the sheet takes, in pixels.
pub const MIN_SIDE: u32 = 64;
pub const MAX_SIDE: u32 = 8192;

/// What New offers before anything is remembered: 4:5, Zyme Draw's, and
/// Promise's fixed size until [223].
pub const DEFAULT: (u32, u32) = (1600, 2000);

/// The sheet's presets: a name and a size.
pub const PRESETS: [(&str, (u32, u32)); 5] = [
    ("4:5", (1600, 2000)),
    ("Square", (2048, 2048)),
    ("3:2", (2400, 1600)),
    ("2:3", (1600, 2400)),
    ("16:9", (2560, 1440)),
];

/// The size typed into the sheet, as width and height in pixels: whole
/// numbers from 64 to 8192, spaces around them ignored. Any number in that
/// range, odd ones too. The error says what's wrong, for the sheet.
pub fn parse(width: &str, height: &str) -> Result<(u32, u32), String> {
    let side = |text: &str, name: &str| {
        let side: u32 = text.trim().parse().map_err(|_| format!("The {name} is a whole number of pixels."))?;
        if (MIN_SIDE..=MAX_SIDE).contains(&side) {
            Ok(side)
        } else {
            Err(format!("The {name} is {MIN_SIDE} to {MAX_SIDE} px."))
        }
    };
    Ok((side(width, "width")?, side(height, "height")?))
}

/// A size as the sheet and the status line write it.
pub fn label((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}

/// How many recent sizes the sheet offers ([248]).
pub const RECENT: usize = 5;

/// The sizes New made lately, newest first, and where they're kept: one
/// list for every app with a New sheet ([248]), so a size made in Z is
/// offered in Promise.
pub struct Remembered {
    /// `<config>/zyme/canvas.json`; `None` without a config folder, when
    /// the sizes are remembered for the session only.
    file: Option<PathBuf>,
    /// The list as this app last knew it: what's offered while the file
    /// has none or can't be read.
    held: Vec<(u32, u32)>,
}

impl Remembered {
    /// The sizes kept in `file`. A missing file, one that can't be read,
    /// or no list in it offers `DEFAULT` and no recent sizes.
    pub fn open(file: Option<PathBuf>) -> Remembered {
        let held = file.as_deref().and_then(read).unwrap_or_default();
        Remembered { file, held }
    }

    /// The shared file, `canvas.json` beside the central config's
    /// `io.json`: the canvas's own, since every app with a New sheet draws
    /// it from `zyme-canvas`.
    pub fn shared(io_json: &Path) -> Option<PathBuf> {
        settings::beside(io_json, "canvas")
    }

    /// The recent sizes, newest first, at most `RECENT`: read again from
    /// the file each time, so another app's latest is seen at once.
    pub fn recent(&self) -> Vec<(u32, u32)> {
        self.file.as_deref().and_then(read).unwrap_or_else(|| self.held.clone())
    }

    /// The size New offers: the last one made, or `DEFAULT`.
    pub fn size(&self) -> (u32, u32) {
        self.recent().first().copied().unwrap_or(DEFAULT)
    }

    /// New made a piece `size`: it goes to the top of the list (out of
    /// its old place if it was there), written to the file at once.
    /// Whatever else the file holds stays.
    pub fn remember(&mut self, size: (u32, u32)) -> io::Result<()> {
        self.held = pushed(&self.recent(), size);
        let Some(file) = &self.file else { return Ok(()) };
        let list = self
            .held
            .iter()
            .map(|&(width, height)| Value::Array(vec![Value::from(width), Value::from(height)]))
            .collect();
        settings::store(file, "recent", Some(Value::Array(list)))
    }
}

/// `list` with `size` at the top, once, and at most `RECENT` long.
pub fn pushed(list: &[(u32, u32)], size: (u32, u32)) -> Vec<(u32, u32)> {
    std::iter::once(size).chain(list.iter().copied().filter(|&other| other != size)).take(RECENT).collect()
}

/// The list in the file, if it has one: each size within the limits, once,
/// at most `RECENT`.
fn read(file: &Path) -> Option<Vec<(u32, u32)>> {
    let settings = settings::read(file)?;
    let side = |value: &Value| value.as_u64().and_then(|side| u32::try_from(side).ok());
    let sizes = settings["recent"].as_array()?.iter().filter_map(|pair| {
        let size = (side(&pair[0])?, side(&pair[1])?);
        parse(&size.0.to_string(), &size.1.to_string()).ok()
    });
    Some(sizes.rev().fold(Vec::new(), |list, size| pushed(&list, size)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_typed_size_is_whole_pixels_within_the_limits() {
        assert_eq!(parse("1600", " 2000 "), Ok((1600, 2000)));
        assert_eq!(parse("64", "8192"), Ok((64, 8192)));
        assert_eq!(parse("777", "333"), Ok((777, 333)), "odd sizes stay odd");
        assert!(parse("63", "100").is_err());
        assert!(parse("100", "8193").is_err());
        assert!(parse("12.5", "100").is_err());
        assert!(parse("", "100").is_err());
        assert!(parse("100", "-4").is_err());
        assert!(PRESETS.iter().all(|&(_, (w, h))| parse(&w.to_string(), &h.to_string()).is_ok()));
    }

    #[test]
    fn the_recent_sizes_are_newest_first_five_at_most_each_once() {
        let mut list = Vec::new();
        for size in [(100, 100), (200, 200), (300, 300)] {
            list = pushed(&list, size);
        }
        assert_eq!(list, [(300, 300), (200, 200), (100, 100)], "newest first");
        list = pushed(&list, (100, 100));
        assert_eq!(list, [(100, 100), (300, 300), (200, 200)], "used again, to the top, not twice");
        for size in [(400, 400), (500, 500), (600, 600)] {
            list = pushed(&list, size);
        }
        assert_eq!(list, [(600, 600), (500, 500), (400, 400), (100, 100), (300, 300)], "five, the oldest gone");
        assert_eq!(pushed(&list, (600, 600)), list, "the newest again changes nothing");
    }

    #[test]
    fn new_remembers_the_recent_sizes_in_one_shared_file() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-size-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = Remembered::shared(&dir.join("zyme/io.json")).expect("beside");
        assert_eq!(file, dir.join("zyme/canvas.json"));
        let nothing = Remembered::open(Some(file.clone()));
        assert_eq!(nothing.size(), DEFAULT, "nothing yet");
        assert!(nothing.recent().is_empty(), "and no list");

        // Z and Promise each hold the file open; what one makes, the other
        // offers next, without a restart.
        let mut z = Remembered::open(Some(file.clone()));
        let mut promise = Remembered::open(Some(file.clone()));
        z.remember((2560, 1440)).expect("written");
        z.remember((2256, 1504)).expect("written");
        assert_eq!(promise.size(), (2256, 1504));
        assert_eq!(promise.recent(), [(2256, 1504), (2560, 1440)]);
        promise.remember((2560, 1440)).expect("written");
        assert_eq!(z.recent(), [(2560, 1440), (2256, 1504)], "moved up, not twice");
        assert_eq!(Remembered::open(Some(file.clone())).recent(), [(2560, 1440), (2256, 1504)], "read back");

        // Whatever else is in the file stays; a size out of the limits, a
        // repeat, or anything past five is never offered.
        fs::write(
            &file,
            r#"{"later": true, "recent": [[10, 10], [700, 700], [800, 800], [700, 700], [900, 900], [1000, 1000], [1100, 1100], [1200, 1200]]}"#,
        )
        .expect("scratch");
        assert_eq!(
            Remembered::open(Some(file.clone())).recent(),
            [(700, 700), (800, 800), (900, 900), (1000, 1000), (1100, 1100)]
        );
        let mut sizes = Remembered::open(Some(file.clone()));
        sizes.remember((777, 333)).expect("written");
        let settings = settings::read(&file).expect("json");
        assert_eq!(settings["later"], Value::Bool(true));
        assert_eq!(Remembered::open(Some(file)).size(), (777, 333));

        // No config folder: remembered for the session.
        let mut session = Remembered::open(None);
        session.remember((2048, 2048)).expect("nothing to write");
        session.remember((640, 480)).expect("nothing to write");
        assert_eq!(session.recent(), [(640, 480), (2048, 2048)]);
        let _ = fs::remove_dir_all(&dir);
    }
}
