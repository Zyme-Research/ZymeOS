//! The `"background"` area ([147]): what the shell draws under everything,
//! a picture or a plain colour, with Zyme OS's logo centred over it or not
//! ([217]), as Settings ▸ Background writes it and `zyme-shell` follows it.
//!
//! ```json
//! "background": {
//!   "kind": "picture",
//!   "picture": "/home/me/Zyme/dunes.jpg",
//!   "fit": "fill",
//!   "colour": "#1a1a1a",
//!   "logo": true,
//!   "logo_size": "medium",
//!   "logo_look": "light",
//!   "recent": ["/home/me/Zyme/dunes.jpg", "/home/me/Zyme/sea.png"]
//! }
//! ```
//!
//! Nothing saved is the plain colour, the theme's ground, with the logo.
//! The colour is the ground under a picture that doesn't cover the screen
//! (Fit, Centre, a Tile's last row) and the whole background in
//! `"colour"`; until one is chosen it is the theme's ground, and follows
//! the theme ([219]): `rgb`, `hex` and `drawn` are given the theme's ground
//! (`crate::theme`). A colour chosen stays the person's. A `"picture"`
//! kind with no path (Zyme's own wallpaper until [217]) reads as the
//! colour. The logo is on unless `"logo"` is `false`, so a file from before
//! the field has it, and Medium, an eighth of the screen's width, unless
//! `"logo_size"` says Small or Large ([221]), and Light, as it always was
//! drawn, unless `"logo_look"` says Dark or Glass ([238]).
//! The library half: the shell reads this with no UI toolkit.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The area's name in `settings.json`.
pub const AREA: &str = "background";

/// How many recent pictures are kept to pick again.
pub const RECENT: usize = 6;

/// A colour, red, green and blue.
pub type Rgb = [u8; 3];

/// Grey's ground (`crate::theme::GREY`, `Theme.ground`'s own): the colour
/// until one is chosen, under the default theme.
pub const GROUND: Rgb = crate::theme::GREY.ground;

/// The colours offered beside the hex field, after the theme's ground
/// ([`swatches`]): neutral darks to the ink, so the bars and windows (ground
/// and ink themselves) read on any of them as they do on the ground.
pub const SWATCHES: [Rgb; 5] =
    [[0x0e, 0x0e, 0x0f], [0x2a, 0x2a, 0x28], [0x3d, 0x3f, 0x3b], [0x6b, 0x6b, 0x66], [0xe9, 0xe9, 0xe3]];

/// The swatches the page offers: the theme's `ground` first, then
/// [`SWATCHES`].
pub fn swatches(ground: Rgb) -> Vec<Rgb> {
    std::iter::once(ground).chain(SWATCHES).collect()
}

/// How large the logo is drawn: a share of the screen's width ([221]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogoSize {
    /// A twelfth.
    Small,
    /// An eighth (the default).
    #[default]
    Medium,
    /// A quarter, as it was drawn before [221].
    Large,
}

impl LogoSize {
    pub const ALL: [LogoSize; 3] = [LogoSize::Small, LogoSize::Medium, LogoSize::Large];

    /// As the page's buttons and `settings.json` write it.
    pub fn name(self) -> &'static str {
        match self {
            LogoSize::Small => "small",
            LogoSize::Medium => "medium",
            LogoSize::Large => "large",
        }
    }

    pub fn named(name: &str) -> Option<LogoSize> {
        LogoSize::ALL.into_iter().find(|size| size.name() == name)
    }

    /// Its width as a share of the screen's.
    pub fn share(self) -> f32 {
        match self {
            LogoSize::Small => 1.0 / 12.0,
            LogoSize::Medium => 1.0 / 8.0,
            LogoSize::Large => 1.0 / 4.0,
        }
    }
}

/// How the logo looks ([238]): drawn in the light grey (the default, and
/// the theme's dark ink on a light theme, as before), in the dark ink, or
/// as glass, the background showing through it bent and lit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogoLook {
    #[default]
    Light,
    Dark,
    Glass,
}

impl LogoLook {
    pub const ALL: [LogoLook; 3] = [LogoLook::Light, LogoLook::Dark, LogoLook::Glass];

    /// As the page's buttons and `settings.json` write it.
    pub fn name(self) -> &'static str {
        match self {
            LogoLook::Light => "light",
            LogoLook::Dark => "dark",
            LogoLook::Glass => "glass",
        }
    }

    pub fn named(name: &str) -> Option<LogoLook> {
        LogoLook::ALL.into_iter().find(|look| look.name() == name)
    }
}

/// A picture, or the colour alone (the default).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Picture,
    #[default]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub kind: Kind,
    /// The picture last chosen, kept while the colour is shown; `None`
    /// until one is (and then the `"picture"` kind is the colour).
    pub picture: Option<PathBuf>,
    pub fit: Fit,
    /// `#rrggbb`; `None` (or one that isn't a colour) is the ground.
    pub colour: Option<String>,
    /// Zyme OS's logo, centred over the colour or the picture; on until
    /// switched off.
    pub logo: bool,
    /// How large the logo is; Medium until another is chosen.
    pub logo_size: LogoSize,
    /// How it looks; Light until another is chosen.
    pub logo_look: LogoLook,
    /// Pictures chosen before, newest first, at most [`RECENT`].
    pub recent: Vec<PathBuf>,
}

impl Default for Background {
    fn default() -> Background {
        Background {
            kind: Kind::default(),
            picture: None,
            fit: Fit::default(),
            colour: None,
            logo: true,
            logo_size: LogoSize::default(),
            logo_look: LogoLook::default(),
            recent: Vec::new(),
        }
    }
}

impl Background {
    /// The colour: the theme's `ground` until one is chosen.
    pub fn rgb(&self, ground: Rgb) -> Rgb {
        self.colour.as_deref().and_then(parse_hex).unwrap_or(ground)
    }

    /// The colour as the hex field shows it.
    pub fn hex(&self, ground: Rgb) -> String {
        hex(self.rgb(ground))
    }

    /// The colour alone, and the theme's: none chosen, so it follows the
    /// theme.
    pub fn follow_theme(&mut self) {
        self.kind = Kind::Colour;
        self.colour = None;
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

    /// The colour alone, as typed or picked. Text that isn't a colour
    /// changes nothing and says so.
    pub fn choose_colour(&mut self, text: &str) -> bool {
        let Some(rgb) = parse_hex(text) else { return false };
        self.kind = Kind::Colour;
        self.colour = Some(hex(rgb));
        true
    }

    /// The picture that's the background, if one is: the `"picture"` kind
    /// with a path.
    pub fn shown_picture(&self) -> Option<&Path> {
        match self.kind {
            Kind::Picture => self.picture.as_deref(),
            Kind::Colour => None,
        }
    }

    /// What the shell draws over the theme's `ground`, leaving out what
    /// only the page keeps (the recent pictures): a change here is a new
    /// wallpaper.
    pub fn drawn(&self, ground: Rgb) -> Drawn {
        let colour = self.rgb(ground);
        let ground = match self.shown_picture() {
            None => Ground::Colour(colour),
            Some(path) => Ground::Picture { path: path.to_owned(), fit: self.fit, colour },
        };
        Drawn { ground, logo: self.logo, logo_size: self.logo_size, logo_look: self.logo_look }
    }
}

/// What's on the screen under everything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub ground: Ground,
    /// The logo, centred over the ground.
    pub logo: bool,
    pub logo_size: LogoSize,
    pub logo_look: LogoLook,
}

impl Drawn {
    /// The logo is shown as glass, worked out over what's under it.
    pub fn glass(&self) -> bool {
        self.logo && self.logo_look == LogoLook::Glass
    }
}

/// The colour, or a picture over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ground {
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

    fn colour(rgb: Rgb) -> Drawn {
        Drawn { ground: Ground::Colour(rgb), logo: true, logo_size: LogoSize::Medium, logo_look: LogoLook::Light }
    }

    #[test]
    fn nothing_saved_is_the_ground_with_the_logo() {
        let background = Settings::default().area::<Background>(AREA);
        assert_eq!(background, Background::default());
        assert_eq!(background.drawn(GROUND), colour(GROUND));
        assert_eq!(background.fit, Fit::Fill);
        assert_eq!(background.hex(GROUND), "#1a1a1a", "the theme's ground");
        let blue = [0x00, 0x47, 0xab];
        assert_eq!(background.drawn(blue), colour(blue), "and Research blue's under it");
    }

    #[test]
    fn the_logo_reads_as_on_unless_switched_off() {
        // A file from before the field, with a picture chosen: it's kept,
        // with the logo over it.
        let settings = Settings::from_json(
            br#"{"background": {"kind": "picture", "picture": "/home/me/Zyme/sea.png", "fit": "centre"}}"#,
        )
        .expect("parse");
        let background = settings.area::<Background>(AREA);
        assert!(background.logo, "absent reads as on");
        assert_eq!(
            background.drawn(GROUND),
            Drawn {
                ground: Ground::Picture { path: "/home/me/Zyme/sea.png".into(), fit: Fit::Centre, colour: GROUND },
                logo: true,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light
            }
        );
        // Zyme's own wallpaper as it was stored: the colour now.
        let settings =
            Settings::from_json(br##"{"background": {"kind": "picture", "picture": null, "colour": "#3d3f3b"}}"##)
                .expect("parse");
        assert_eq!(settings.area::<Background>(AREA).drawn(GROUND), colour([0x3d, 0x3f, 0x3b]));

        let scratch = Scratch::new("background-logo");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let background = Background { logo: false, ..Background::default() };
        store.change(|s| s.set_area(AREA, &background).expect("serialise")).expect("write");
        let stored = store.read().expect("read");
        assert_eq!(stored.get(AREA, "logo"), Some(&json!(false)));
        assert_eq!(
            stored.area::<Background>(AREA).drawn(GROUND),
            Drawn {
                ground: Ground::Colour(GROUND),
                logo: false,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light
            }
        );
    }

    #[test]
    fn the_logo_size_round_trips_and_absent_is_medium() {
        let settings = Settings::from_json(br#"{"background": {"logo": true}}"#).expect("parse");
        assert_eq!(settings.area::<Background>(AREA).logo_size, LogoSize::Medium, "absent reads as Medium");
        let scratch = Scratch::new("background-logo-size");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        for size in LogoSize::ALL {
            let background = Background { logo_size: size, ..Background::default() };
            store.change(|s| s.set_area(AREA, &background).expect("serialise")).expect("write");
            let stored = store.read().expect("read");
            assert_eq!(stored.get(AREA, "logo_size"), Some(&json!(size.name())));
            assert_eq!(stored.area::<Background>(AREA).drawn(GROUND).logo_size, size);
            assert_eq!(LogoSize::named(size.name()), Some(size));
        }
        assert_eq!(LogoSize::Large.share(), 0.25, "Large is the old quarter");
        assert_eq!(LogoSize::Medium.share(), 0.125, "Medium half of it");
    }

    #[test]
    fn the_logo_look_round_trips_and_absent_is_light() {
        let settings = Settings::from_json(br#"{"background": {"logo": true, "logo_size": "large"}}"#).expect("parse");
        let background = settings.area::<Background>(AREA);
        assert_eq!(background.logo_look, LogoLook::Light, "absent reads as Light: nothing changes");
        assert_eq!(background.logo_size, LogoSize::Large, "beside the rest, kept");
        assert!(!background.drawn(GROUND).glass());
        let scratch = Scratch::new("background-logo-look");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        for look in LogoLook::ALL {
            let background = Background { logo_look: look, ..Background::default() };
            store.change(|s| s.set_area(AREA, &background).expect("serialise")).expect("write");
            let stored = store.read().expect("read");
            assert_eq!(stored.get(AREA, "logo_look"), Some(&json!(look.name())));
            let drawn = stored.area::<Background>(AREA).drawn(GROUND);
            assert_eq!(drawn.logo_look, look);
            assert_eq!(drawn.glass(), look == LogoLook::Glass);
            assert_eq!(LogoLook::named(look.name()), Some(look));
        }
        assert_eq!(LogoLook::named("frosted"), None);
        // Glass with the logo off is no logo at all.
        let off = Background { logo: false, logo_look: LogoLook::Glass, ..Background::default() };
        assert!(!off.drawn(GROUND).glass());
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
            read.drawn(GROUND).ground,
            Ground::Picture { path: "/home/me/Zyme/dunes.jpg".into(), fit: Fit::Centre, colour: [0x2a, 0x2a, 0x28] }
        );
        let stored = store.read().expect("read");
        assert_eq!(stored.get(AREA, "fit"), Some(&json!("centre")));
        assert_eq!(stored.get(AREA, "colour"), Some(&json!("#2a2a28")));
        assert_eq!(stored.get(AREA, "logo"), Some(&json!(true)));

        // The colour alone: the picture is kept to go back to.
        let mut plain = read;
        assert!(!plain.choose_colour("teal"), "not a colour: nothing changes");
        assert_eq!(plain.kind, Kind::Picture);
        assert!(plain.choose_colour("e9e9e3"));
        store.change(|s| s.set_area(AREA, &plain).expect("serialise")).expect("write");
        let stored: Background = store.read().expect("read").area(AREA);
        assert_eq!(stored.drawn(GROUND), colour([0xe9, 0xe9, 0xe3]));
        assert_eq!(stored.picture, Some(PathBuf::from("/home/me/Zyme/dunes.jpg")));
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
        assert_eq!(settings.area::<Background>(AREA).drawn(GROUND), colour(GROUND), "a bad colour is the ground");
    }

    #[test]
    fn a_follower_sees_a_new_background() {
        let scratch = Scratch::new("background-follow");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let mut follow = Follow::new(store.clone());
        assert_eq!(follow.settings().area::<Background>(AREA).drawn(GROUND), colour(GROUND));
        let mut background = Background::default();
        background.choose_colour("#3d3f3b");
        store.change(|s| s.set_area(AREA, &background).expect("serialise")).expect("write");
        assert!(follow.refresh());
        assert_eq!(follow.settings().area::<Background>(AREA).drawn(GROUND), colour([0x3d, 0x3f, 0x3b]));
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
        assert_eq!(swatches(GROUND)[0], GROUND, "the ground first");
        assert_eq!(swatches([0, 0x47, 0xab])[1..], SWATCHES, "the theme's ground, then the rest");
        assert_eq!(Fit::named("centre"), Some(Fit::Centre));
    }
}
