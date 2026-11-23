//! The desktop's colours and look as Gallery draws them ([383]): the same
//! tokens `zyme-app`'s `Theme` derives from the theme's ground
//! (`crates/zyme-app/ui/theme.slint`), worked out here in Rust because
//! Gallery links no Slint. Every shade is the ground (or the ink) with an
//! Oklch lightness offset, keeping its hue and chroma, rounded to 8 bits as
//! Slint's `Colors.oklch` does, so a themed ground gives the same metal in
//! Gallery as in every other window.
//!
//! [`Follower`] reads the look, the ground and the OWN TITLE BARS switch
//! from `settings.json` through `zyme-settings`' library (the store every
//! app's `zyme_app::theme` reads, without the UI), and looks again every
//! 500 ms (one `stat`), as the apps follow the theme.

use std::time::{Duration, Instant};

use zyme_settings::theme::{self, Look, Theme};
use zyme_settings::title_bars::TitleBars;
use zyme_settings::{Follow, Settings, Store};

/// A straight-alpha colour, its channels sRGB-encoded, 0 to 1: what the
/// overlay's shader writes, as Slint's colours are.
pub type Rgba = [f32; 4];

/// How often settings.json is looked at, as the apps' theme tick.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// `Theme`'s tokens, from one ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub ground: Rgba,
    pub ink: Rgba,
    pub muted: Rgba,
    /// Ink at 22%: Original's hairline.
    pub line: Rgba,
    /// Ink at 8%: hover, and an unfocused Original bar.
    pub wash: Rgba,
    /// The ground at 72%: a menu's shadow.
    pub scrim: Rgba,
    pub metal_top: Rgba,
    pub metal_middle: Rgba,
    pub metal_bottom: Rgba,
    pub outline: Rgba,
    pub etch: Rgba,
    pub channel: Rgba,
    /// The etch at 80%: a channel's top shadow.
    pub inset: Rgba,
}

impl Default for Palette {
    fn default() -> Self {
        Palette::from_ground(theme::GREY.ground)
    }
}

fn to_rgba(rgb: [u8; 3]) -> Rgba {
    [
        f32::from(rgb[0]) / 255.0,
        f32::from(rgb[1]) / 255.0,
        f32::from(rgb[2]) / 255.0,
        1.0,
    ]
}

/// `colour` at `alpha`.
pub fn with_alpha(colour: Rgba, alpha: f32) -> Rgba {
    [colour[0], colour[1], colour[2], colour[3] * alpha]
}

fn linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(channel: f64) -> f64 {
    if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}

/// An sRGB colour as Oklab's (L, a, b).
fn oklab(rgb: [u8; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(|c| linear(f64::from(c) / 255.0));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

/// Oklab's (L, a, b) back to sRGB, clamped and rounded to 8 bits.
fn from_oklab([lightness, a, b]: [f64; 3]) -> [u8; 3] {
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    let rgb = [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
    ];
    rgb.map(|c| {
        (encoded(c.clamp(0.0, 1.0)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

/// `rgb` with its Oklch lightness moved by `offset` (held to 0..=1), its
/// hue and chroma kept.
fn shade(rgb: [u8; 3], offset: f64) -> [u8; 3] {
    let [lightness, a, b] = oklab(rgb);
    from_oklab([(lightness + offset).clamp(0.0, 1.0), a, b])
}

/// `rgb` at Oklch lightness `lightness`, its hue and chroma kept.
fn at_lightness(rgb: [u8; 3], lightness: f64) -> [u8; 3] {
    let [_, a, b] = oklab(rgb);
    from_oklab([lightness.clamp(0.0, 1.0), a, b])
}

impl Palette {
    /// `Theme`'s tokens for `ground`, as theme.slint derives them.
    pub fn from_ground(ground: [u8; 3]) -> Palette {
        let ink = theme::ink(ground);
        let luminance = theme::luminance(ground);
        let ink_lightness = oklab(ink)[0];
        // Ink moved 0.284 towards the ground, never closer than 4.5:1.
        let muted = if theme::is_light(ground) {
            let floor = ((luminance + 0.05) / 4.5 - 0.05).max(0.0).cbrt() - 0.02;
            at_lightness(ink, (ink_lightness + 0.284).min(floor).max(0.0))
        } else {
            let floor = (4.5 * (luminance + 0.05) - 0.05).min(1.0).cbrt() + 0.01;
            at_lightness(ink, (ink_lightness - 0.284).max(floor).min(1.0))
        };
        let ink = to_rgba(ink);
        let etch = to_rgba(shade(ground, -0.096));
        Palette {
            ground: to_rgba(ground),
            ink,
            muted: to_rgba(muted),
            line: with_alpha(ink, 0.22),
            wash: with_alpha(ink, 0.08),
            scrim: with_alpha(to_rgba(ground), 0.72),
            metal_top: to_rgba(shade(ground, 0.099)),
            metal_middle: to_rgba(shade(ground, 0.043)),
            metal_bottom: to_rgba(shade(ground, 0.030)),
            outline: to_rgba(shade(ground, -0.073)),
            etch,
            channel: to_rgba(shade(ground, -0.031)),
            inset: with_alpha(etch, 0.8),
        }
    }
}

/// How Gallery is to look: the desktop's look and colours, and whether it
/// draws its own frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub look: Look,
    pub palette: Palette,
    /// Settings' OWN TITLE BARS (its default the look's): whether Gallery
    /// draws its frame and bar, and Wayfire none.
    pub own_bar: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style::from_settings(&Settings::default())
    }
}

impl Style {
    /// The style `settings` keep.
    pub fn from_settings(settings: &Settings) -> Style {
        let theme = Theme::read(settings);
        let look = theme.look();
        Style {
            look,
            palette: Palette::from_ground(theme.ground()),
            own_bar: TitleBars::read(settings).own(look),
        }
    }

    /// A fixed style, for the commands with no window.
    pub fn fixed(look: Look) -> Style {
        Style {
            look,
            palette: Palette::default(),
            own_bar: true,
        }
    }
}

/// The style, kept in step with settings.json.
pub struct Follower {
    follow: Option<Follow>,
    style: Style,
    looked: Instant,
}

impl Follower {
    /// The user's settings.json, followed; the defaults with none.
    pub fn user() -> Follower {
        Follower::with(Store::open())
    }

    pub fn with(store: Option<Store>) -> Follower {
        let follow = store.map(Follow::new);
        let style = follow.as_ref().map_or_else(Style::default, |follow| {
            Style::from_settings(follow.settings())
        });
        Follower {
            follow,
            style,
            looked: Instant::now(),
        }
    }

    pub fn style(&self) -> Style {
        self.style
    }

    /// Looks at settings.json if it's been 500 ms since the last look.
    /// Returns whether the style changed.
    pub fn poll(&mut self, now: Instant) -> bool {
        if now.duration_since(self.looked) < FOLLOW_EVERY {
            return false;
        }
        self.looked = now;
        let Some(follow) = self.follow.as_mut() else {
            return false;
        };
        if !follow.refresh() {
            return false;
        }
        let style = Style::from_settings(follow.settings());
        let changed = style != self.style;
        self.style = style;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(colour: Rgba) -> String {
        let [r, g, b, _] = colour.map(|c| (c * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    #[test]
    fn grey_gives_the_shades_theme_slint_gives() {
        // The values `core/tight-bevel.md` §3.3 and `core/app-feel.md` §2
        // give for Grey.
        let grey = Palette::default();
        assert_eq!(hex(grey.ground), "#1a1a1a");
        assert_eq!(hex(grey.ink), "#e9e9e3");
        assert_eq!(hex(grey.muted), "#8f8f8a");
        assert_eq!(hex(grey.metal_top), "#323232");
        assert_eq!(hex(grey.metal_middle), "#242424");
        assert_eq!(hex(grey.metal_bottom), "#212121");
        assert_eq!(hex(grey.outline), "#0a0a0a");
        assert_eq!(hex(grey.etch), "#060606");
        assert_eq!(hex(grey.channel), "#131313");
    }

    #[test]
    fn research_blue_keeps_its_hue_and_its_muted() {
        let blue = Palette::from_ground(theme::RESEARCH_BLUE.ground);
        assert_eq!(hex(blue.ground), "#0047ab");
        assert_eq!(hex(blue.muted), "#c1c1bb");
        let [r, g, b, _] = blue.metal_top;
        assert!(b > g && g > r, "the metal is blue: {}", hex(blue.metal_top));
    }

    #[test]
    fn the_style_follows_the_stored_look_and_switch() {
        let read =
            |json: &str| Style::from_settings(&Settings::from_json(json.as_bytes()).expect("json"));
        let plain = read("{}");
        assert_eq!(plain.look, Look::Original);
        assert!(!plain.own_bar, "Original's default is Wayfire's bar");
        let bevel = read(r##"{"theme": {"look": "tight-bevel", "ground": "#0047ab"}}"##);
        assert_eq!(bevel.look, Look::TightBevel);
        assert!(bevel.own_bar, "Tight bevel's default is its own frame");
        assert_eq!(hex(bevel.palette.ground), "#0047ab");
        let off = read(r#"{"theme": {"look": "tight-bevel"}, "title_bars": {"apps_draw": false}}"#);
        assert!(!off.own_bar);
    }
}
