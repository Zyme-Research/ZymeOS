//! Z's canvas sizes (`apps/z.md` §2: any size, Photoshop's way): the size
//! sheet's presets and limits, a typed size read, and the size New offers,
//! remembered from the last one chosen in Z's own settings file,
//! `<config>/zyme/z.json` (beside `io.json`, which holds only folders).
//!
//! The limits are the sheet's: 64 to 8192 px a side. `.zyme` refuses
//! nothing bigger, and neither does the canvas.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The smallest and largest side the sheet takes, in pixels.
pub const MIN_SIDE: u32 = 64;
pub const MAX_SIDE: u32 = 8192;

/// What New offers before anything is remembered: 4:5, Zyme Draw's and
/// Promise's.
pub const DEFAULT: (u32, u32) = (1600, 2000);

/// The sheet's presets: a name and a size.
pub const PRESETS: [(&str, (u32, u32)); 5] = [
    ("4:5", (1600, 2000)),
    ("Square", (2048, 2048)),
    ("3:2", (2400, 1600)),
    ("2:3", (1600, 2400)),
    ("16:9", (2560, 1440)),
];

/// Z's settings file's name, beside `io.json`.
const FILE: &str = "z.json";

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

/// The size New offers, and where it's remembered.
pub struct Remembered {
    /// `<config>/zyme/z.json`; `None` without a config folder, when the
    /// size is remembered for the session only.
    file: Option<PathBuf>,
    size: (u32, u32),
}

impl Remembered {
    /// Reads the size New last made from `file`. A missing file, one that
    /// can't be read, or a size outside the limits offers `DEFAULT`.
    pub fn open(file: Option<PathBuf>) -> Remembered {
        let size = file.as_deref().and_then(read).unwrap_or(DEFAULT);
        Remembered { file, size }
    }

    /// Z's settings file beside the central config's `io.json`.
    pub fn beside(io_json: &Path) -> Option<PathBuf> {
        io_json.parent().map(|dir| dir.join(FILE))
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// New made a piece `size`: it's what New offers next, written to the
    /// file at once. Whatever else the file holds stays.
    pub fn remember(&mut self, size: (u32, u32)) -> io::Result<()> {
        self.size = size;
        let Some(file) = &self.file else { return Ok(()) };
        let mut settings = fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        settings["new"] = serde_json::json!({ "width": size.0, "height": size.1 });
        write(file, &settings)
    }
}

/// The size in the file, if it has one within the limits.
fn read(file: &Path) -> Option<(u32, u32)> {
    let settings: serde_json::Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let side = |name: &str| settings["new"][name].as_u64().and_then(|side| u32::try_from(side).ok());
    let size = (side("width")?, side("height")?);
    parse(&size.0.to_string(), &size.1.to_string()).ok()
}

/// Writes `settings` as zyme-io writes `io.json`: a whole new file beside
/// it, named for this process, then renamed in, so a reader never sees half
/// a file.
fn write(file: &Path, settings: &serde_json::Value) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    json.push(b'\n');
    let beside = file.with_file_name(format!(".{FILE}.{}.tmp", std::process::id()));
    fs::write(&beside, json)?;
    fs::rename(&beside, file).inspect_err(|_| {
        let _ = fs::remove_file(&beside);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn new_remembers_the_last_size_in_its_own_file() {
        let dir = std::env::temp_dir().join(format!("zyme-z-size-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = Remembered::beside(&dir.join("zyme/io.json")).expect("beside");
        assert_eq!(file, dir.join("zyme/z.json"));
        assert_eq!(Remembered::open(Some(file.clone())).size(), DEFAULT, "nothing yet");

        let mut sizes = Remembered::open(Some(file.clone()));
        sizes.remember((2560, 1440)).expect("written");
        assert_eq!(sizes.size(), (2560, 1440));
        assert_eq!(Remembered::open(Some(file.clone())).size(), (2560, 1440), "read back");

        // Whatever else is in the file stays.
        fs::write(&file, r#"{"later": true, "new": {"width": 10, "height": 10}}"#).expect("scratch");
        assert_eq!(Remembered::open(Some(file.clone())).size(), DEFAULT, "out of the limits");
        let mut sizes = Remembered::open(Some(file.clone()));
        sizes.remember((777, 333)).expect("written");
        let settings: serde_json::Value = serde_json::from_slice(&fs::read(&file).expect("read")).expect("json");
        assert_eq!(settings["later"], serde_json::json!(true));
        assert_eq!(Remembered::open(Some(file)).size(), (777, 333));

        // No config folder: remembered for the session.
        let mut session = Remembered::open(None);
        session.remember((2048, 2048)).expect("nothing to write");
        assert_eq!(session.size(), (2048, 2048));
        let _ = fs::remove_dir_all(&dir);
    }
}
