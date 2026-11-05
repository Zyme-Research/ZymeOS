//! The `"background"` area ([147]): what the shell draws under everything,
//! a picture or a plain colour, as Settings ▸ Background writes it and
//! `zyme-shell` follows it.
//!
//! ```json
//! "background": {
//!   "kind": "picture",
//!   "picture": "/home/me/Zyme/dunes.jpg",
//!   "fit": "fill",
//!   "colour": "#1a1a1a",
//!   "recent": ["/home/me/Zyme/dunes.jpg", "/home/me/Zyme/sea.png"]
//! }
//! ```
//!
//! Nothing saved is Zyme's own wallpaper (a picture with no path), filled
//! to the screen. The colour is the ground under a picture that doesn't
//! cover the screen (Fit, Centre, a Tile's last row) and the whole
//! background in `"colour"`; until one is chosen it is the theme's ground.
//! The library half: the shell reads this with no UI toolkit.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The area's name in `settings.json`.
pub const AREA: &str = "background";

/// How many recent pictures are kept to pick again.
pub const RECENT: usize = 6;

/// A colour, red, green and blue.
pub type Rgb = [u8; 3];

/// The desktop language's ground (`Theme.ground`): the colour until one
/// is chosen.
pub const GROUND: Rgb = [0x1a, 0x1a, 0x1a];

/// The colours offered beside the hex field, the ground first: neutral
/// darks to the ink, so the bars and windows (ground and ink themselves)
/// read on any of them as they do on the ground.
pub const SWATCHES: [Rgb; 6] =
    [GROUND, [0x0e, 0x0e, 0x0f], [0x2a, 0x2a, 0x28], [0x3d, 0x3f, 0x3b], [0x6b, 0x6b, 0x66], [0xe9, 0xe9, 0xe3]];

/// A picture, or the colour alone.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Picture,
    Colour,
}

/// How a picture meets the screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Covers the screen, cropping what's over (the default).
    #[default]
    Fill,
    /// All of it on the screen, the colour round it.
    Fit,
    /// At its own size in the middle, cropped or with the colour round it.
    Centre,
    /// At its own size, repeated from the top left.
    Tile,
}

impl Fit {
    pub const ALL: [Fit; 4] = [Fit::Fill, Fit::Fit, Fit::Centre, Fit::Tile];

    /// As the page's buttons and `settings.json` write it.
    pub fn name(self) -> &'static str {
        match self {
            Fit::Fill => "fill",
            Fit::Fit => "fit",
            Fit::Centre => "centre",
            Fit::Tile => "tile",
        }
    }

    pub fn named(name: &str) -> Option<Fit> {
        Fit::ALL.into_iter().find(|fit| fit.name() == name)
    }
}

/// The area as stored. Every field falls back to its default, so a hand
/// edit that drops one still reads.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub kind: Kind,
    /// `None`: Zyme's own wallpaper. Written as `null`, so choosing Zyme's
    /// again clears a stored path.
    pub picture: Option<PathBuf>,
    pub fit: Fit,
    /// `#rrggbb`; `None` (or one that isn't a colour) is the ground.
    pub colour: Option<String>,
    /// Pictures chosen before, newest first, at most [`RECENT`].
    pub recent: Vec<PathBuf>,
}

impl Background {
    /// The colour, the ground until one is chosen.
    pub fn rgb(&self) -> Rgb {
        self.colour.as_deref().and_then(parse_hex).unwrap_or(GROUND)
    }

    /// The colour as the hex field shows it.
    pub fn hex(&self) -> String {
        hex(self.rgb())
    }

    /// A picture chosen (through the picker, or a recent one): it's the
    /// background now, and first among the recent ones.
    pub fn choose_picture(&mut self, path: &Path) {
        self.kind = Kind::Picture;
        self.picture = Some(path.to_owned());
        self.recent.retain(|recent| recent != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(RECENT);
    }

    /// Zyme's own wallpaper again.
    pub fn choose_zyme(&mut self) {
        self.kind = Kind::Picture;
        self.picture = None;
    }

    /// The colour alone, as typed or picked. Text that isn't a colour
    /// changes nothing and says so.
    pub fn choose_colour(&mut self, text: &str) -> bool {
        let Some(rgb) = parse_hex(text) else { return false };
        self.kind = Kind::Colour;
        self.colour = Some(hex(rgb));
        true
    }

    /// What the shell draws, leaving out what only the page keeps (the
    /// recent pictures): a change here is a new wallpaper.
    pub fn drawn(&self) -> Drawn {
        match (self.kind, &self.picture) {
            (Kind::Colour, _) => Drawn::Colour(self.rgb()),
            (Kind::Picture, None) => Drawn::Zyme,
            (Kind::Picture, Some(path)) => Drawn::Picture { path: path.clone(), fit: self.fit, colour: self.rgb() },
        }
    }
}

/// What's on the screen under everything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawn {
    /// Zyme's own wallpaper, built into the shell, filling the screen.
    Zyme,
    Colour(Rgb),
    /// A picture fitted to the screen, the colour round it.
    Picture {
        path: PathBuf,
        fit: Fit,
        colour: Rgb,
    },
}

/// `#rrggbb` (the `#` may be left out, either case), or `#rgb`.
pub fn parse_hex(text: &str) -> Option<Rgb> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if !digits.is_ascii() {
        return None;
    }
    let byte = |pair: &str| u8::from_str_radix(pair, 16).ok();
    match digits.len() {
        6 => Some([byte(&digits[0..2])?, byte(&digits[2..4])?, byte(&digits[4..6])?]),
        3 => {
            let one = |i: usize| byte(&digits[i..=i]).map(|v| v * 17);
            Some([one(0)?, one(1)?, one(2)?])
        }
        _ => None,
    }
}

/// `#rrggbb`, lowercase.
pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Settings;
    use crate::store::tests::Scratch;
    use crate::{Follow, Store};
    use serde_json::json;

    #[test]
    fn nothing_saved_is_zymes_wallpaper_filled() {
        let background = Settings::default().area::<Background>(AREA);
        assert_eq!(background, Background::default());
        assert_eq!(background.drawn(), Drawn::Zyme);
        assert_eq!(background.fit, Fit::Fill);
        assert_eq!(background.hex(), "#1a1a1a", "the theme's ground");
    }

    #[test]
    fn the_area_round_trips_through_the_store() {
        let scratch = Scratch::new("background");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let mut background = Background::default();
        background.choose_picture(Path::new("/home/me/Zyme/sea.png"));
        background.choose_picture(Path::new("/home/me/Zyme/dunes.jpg"));
        background.fit = Fit::Centre;
        assert!(background.choose_colour("#2A2A28"));
        background.choose_picture(Path::new("/home/me/Zyme/dunes.jpg"));
        store.change(|s| s.set_area(AREA, &background).expect("serialise")).expect("write");

        let read: Background = store.read().expect("read").area(AREA);
        assert_eq!(read, background);
        assert_eq!(read.recent, [PathBuf::from("/home/me/Zyme/dunes.jpg"), PathBuf::from("/home/me/Zyme/sea.png")]);
        assert_eq!(
            read.drawn(),
            Drawn::Picture { path: "/home/me/Zyme/dunes.jpg".into(), fit: Fit::Centre, colour: [0x2a, 0x2a, 0x28] }
        );
        let stored = store.read().expect("read");
        assert_eq!(stored.get(AREA, "fit"), Some(&json!("centre")));
        assert_eq!(stored.get(AREA, "colour"), Some(&json!("#2a2a28")));

        // Back to Zyme's own: the stored path is cleared, the recent kept.
        let mut zyme = read;
        zyme.choose_zyme();
        store.change(|s| s.set_area(AREA, &zyme).expect("serialise")).expect("write");
        let stored = store.read().expect("read");
        assert_eq!(stored.get(AREA, "picture"), Some(&json!(null)));
        assert_eq!(stored.area::<Background>(AREA).drawn(), Drawn::Zyme);
        assert_eq!(stored.area::<Background>(AREA).recent.len(), 2);

        // The colour alone.
        let mut colour = zyme;
        assert!(!colour.choose_colour("teal"), "not a colour: nothing changes");
        assert_eq!(colour.kind, Kind::Picture);
        assert!(colour.choose_colour("e9e9e3"));
        store.change(|s| s.set_area(AREA, &colour).expect("serialise")).expect("write");
        assert_eq!(store.read().expect("read").area::<Background>(AREA).drawn(), Drawn::Colour([0xe9, 0xe9, 0xe3]));
    }

    #[test]
    fn recent_pictures_are_newest_first_without_repeats_and_few() {
        let mut background = Background::default();
        for i in 0..10 {
            background.choose_picture(Path::new(&format!("/p/{i}.png")));
        }
        background.choose_picture(Path::new("/p/7.png"));
        let names: Vec<String> = background.recent.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(names, ["/p/7.png", "/p/9.png", "/p/8.png", "/p/6.png", "/p/5.png", "/p/4.png"]);
    }

    #[test]
    fn a_hand_edit_it_cannot_read_degrades() {
        let settings =
            Settings::from_json(br#"{"background": {"kind": "colour", "colour": "nope", "fit": "stretch"}}"#)
                .expect("parse");
        // An unknown fit can't be read as the type: the whole area is the defaults.
        assert_eq!(settings.area::<Background>(AREA), Background::default());
        let settings = Settings::from_json(br#"{"background": {"kind": "colour", "colour": "nope"}}"#).expect("parse");
        assert_eq!(settings.area::<Background>(AREA).drawn(), Drawn::Colour(GROUND), "a bad colour is the ground");
    }

    #[test]
    fn a_follower_sees_a_new_background() {
        let scratch = Scratch::new("background-follow");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let mut follow = Follow::new(store.clone());
        assert_eq!(follow.settings().area::<Background>(AREA).drawn(), Drawn::Zyme);
        let mut background = Background::default();
        background.choose_colour("#3d3f3b");
        store.change(|s| s.set_area(AREA, &background).expect("serialise")).expect("write");
        assert!(follow.refresh());
        assert_eq!(follow.settings().area::<Background>(AREA).drawn(), Drawn::Colour([0x3d, 0x3f, 0x3b]));
    }

    #[test]
    fn hex_reads_and_writes() {
        assert_eq!(parse_hex("#1A1A1A"), Some(GROUND));
        assert_eq!(parse_hex(" e9e9e3 "), Some([0xe9, 0xe9, 0xe3]));
        assert_eq!(parse_hex("#fff"), Some([255, 255, 255]));
        for bad in ["", "#", "#12345", "#gggggg", "#1234567", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
        assert_eq!(hex([0xe9, 0xe9, 0xe3]), "#e9e9e3");
        assert_eq!(SWATCHES[0], GROUND, "the ground first");
        assert_eq!(Fit::named("centre"), Some(Fit::Centre));
    }
}
