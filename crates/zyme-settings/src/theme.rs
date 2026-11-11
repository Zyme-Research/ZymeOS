//! The `"theme"` area ([219]): the colour every Zyme window, the shell and
//! the title bars are painted on, as Settings ▸ Background's Theme writes
//! it.
//!
//! ```json
//! "theme": { "ground": "#2e5e3a", "custom": "#2e5e3a" }
//! ```
//!
//! A theme is its master colour, the ground: one of [`THEMES`], the short
//! list the author curates (decisions-log, 10 November 2026), or since
//! [229] the third choice, **Custom**, a colour of the person's own picked
//! in `@zyme`'s colour picker. `ground` is what everyone reads; `custom` is
//! Custom's colour, remembered while Grey or Research blue is the theme, so
//! Custom comes back as it was left. A ground that's none of the shipped
//! ones (a colour typed in [221]'s hex field, with no `custom` beside it)
//! is Custom, and its colour. The ink
//! is chosen from the ground's lightness (the light ink on a dark ground, a
//! dark one on a light ground, [`ink`]) and muted is kept at least 4.5:1
//! from the ground; each shade of the ground keeps its lightness offset
//! from it and takes its hue (an Oklch offset). All of it is worked out in
//! `Theme`, `crates/zyme-app/ui/theme.slint`; [`ink`] mirrors its rule for
//! the title bars. Nothing saved, or a ground that isn't a colour, is Grey.
//!
//! Who reads it: `zyme_app::init`, for every Zyme app as it opens (it has
//! its own small reader, as this crate links `zyme-app`); the shell, which
//! follows it at once, and its plain background, which is the ground until
//! a colour is chosen ([`background`](crate::background)); and the Wayfire
//! config `zyme-session` makes, whose title bars take it.

use serde::{Deserialize, Serialize};

use crate::Settings;
use crate::background::{Rgb, hex, parse_hex};
use crate::wayfire::Overlay;

/// The area's name in `settings.json`.
pub const AREA: &str = "theme";

/// One theme on the list: its name and its master colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheme {
    pub name: &'static str,
    pub ground: Rgb,
}

/// The theme until one is chosen: the desktop language's own grey.
pub const GREY: Scheme = Scheme { name: "Grey", ground: [0x1a, 0x1a, 0x1a] };

/// Cobalt: the ground with a hue (the author's ruling, 10 November 2026).
pub const RESEARCH_BLUE: Scheme = Scheme { name: "Research blue", ground: [0x00, 0x47, 0xab] };

/// The themes Settings ships, in order; Custom comes after them.
pub const THEMES: [Scheme; 2] = [GREY, RESEARCH_BLUE];

/// The third choice's name: a colour of the person's own ([229]).
pub const CUSTOM: &str = "Custom";

/// Custom's place among the choices: after the shipped themes.
pub const CUSTOM_INDEX: usize = THEMES.len();

/// Custom's colour before one is picked: a dark green, far enough from
/// both shipped grounds to read as a choice of its own.
pub const FIRST_CUSTOM: Rgb = [0x2e, 0x5e, 0x3a];

/// The ink on a dark ground (`Theme.ink`): Grey's, and every dark theme's.
pub const INK: Rgb = [0xe9, 0xe9, 0xe3];

/// The ink on a light ground ([221]): Grey's own ground.
pub const DARK_INK: Rgb = [0x1a, 0x1a, 0x1a];

/// A colour's relative luminance (WCAG 2), as `Theme.ground-luminance`
/// works it out.
pub fn luminance(rgb: Rgb) -> f64 {
    let linear = |channel: u8| {
        let value = f64::from(channel) / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
}

/// The contrast ratio of two colours (WCAG 2), 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Whether `ground` is light, as `Theme.light` decides it: lighter than
/// where pure white and pure black meet it at the same contrast.
pub fn is_light(ground: Rgb) -> bool {
    let y = luminance(ground) + 0.05;
    y * y > 0.0525
}

/// The ink on `ground`, as `Theme.ink` chooses it: [`INK`], or
/// [`DARK_INK`] on a light ground.
pub fn ink(ground: Rgb) -> Rgb {
    if is_light(ground) { DARK_INK } else { INK }
}

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// `#rrggbb`; `None` (or one that isn't a colour) is Grey.
    pub ground: Option<String>,
    /// Custom's colour, `#rrggbb`, kept while another theme is chosen;
    /// `None` until one is picked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
}

impl Theme {
    pub fn read(settings: &Settings) -> Theme {
        settings.area(AREA)
    }

    /// The theme's ground: Grey's until one is chosen.
    pub fn ground(&self) -> Rgb {
        self.stored().unwrap_or(GREY.ground)
    }

    /// The ground as stored, if it's a colour.
    fn stored(&self) -> Option<Rgb> {
        self.ground.as_deref().and_then(parse_hex)
    }

    /// Makes `scheme` the theme.
    pub fn choose(&mut self, scheme: &Scheme) {
        self.ground = Some(hex(scheme.ground));
    }

    /// Custom's colour: the one picked, else a ground that's none of the
    /// shipped ones (one typed before [229]), else [`FIRST_CUSTOM`].
    pub fn custom(&self) -> Rgb {
        self.custom
            .as_deref()
            .and_then(parse_hex)
            .or_else(|| self.stored().filter(|ground| shipped(*ground).is_none()))
            .unwrap_or(FIRST_CUSTOM)
    }

    /// Makes Custom the theme, at its colour as last left.
    pub fn choose_custom(&mut self) {
        let custom = hex(self.custom());
        self.ground = Some(custom.clone());
        self.custom = Some(custom);
    }

    /// Makes a colour of the person's own the theme, as the picker gives it
    /// (`#rrggbb` or `#rgb`): Custom's colour from now on. Text that isn't
    /// a colour changes nothing.
    pub fn choose_hex(&mut self, text: &str) -> bool {
        let Some(rgb) = parse_hex(text) else { return false };
        self.ground = Some(hex(rgb));
        self.custom = Some(hex(rgb));
        true
    }

    /// Which choice is lit, by the ground: a shipped theme's place in
    /// [`THEMES`], or [`CUSTOM_INDEX`] for any other colour.
    pub fn current(&self) -> usize {
        shipped(self.ground()).unwrap_or(CUSTOM_INDEX)
    }

    /// The title bars: the focused window's is the ground, the others the
    /// ground washed (ink at 8% over it, `Theme.wash`), and the compositor's
    /// own background, shown until the shell's wallpaper maps, the ground.
    /// Nothing while none is chosen, so the base's own (Grey's) stand.
    pub(crate) fn contribute(&self, overlay: &mut Overlay) {
        let Some(ground) = self.stored() else { return };
        overlay.set("decoration", "active_color", format!("{}ff", hex(ground)));
        overlay.set("decoration", "inactive_color", format!("{}ff", hex(washed(ground))));
        let [r, g, b] = ground.map(|channel| f64::from(channel) / 255.0);
        overlay.set("core", "background_color", format!("{r:.3} {g:.3} {b:.3} 1.0"));
    }
}

/// Which shipped theme has `ground` as its own, if one does.
fn shipped(ground: Rgb) -> Option<usize> {
    THEMES.iter().position(|scheme| scheme.ground == ground)
}

/// `ground` under the wash: its ink at 8% over it, as the window draws it.
pub fn washed(ground: Rgb) -> Rgb {
    let mut out = ground;
    for (channel, ink) in out.iter_mut().zip(ink(ground)) {
        let mixed = f64::from(*channel) * 0.92 + f64::from(ink) * 0.08;
        *channel = mixed.round().clamp(0.0, 255.0) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    use crate::{Follow, Store};
    use serde_json::json;

    #[test]
    fn nothing_saved_is_grey() {
        let theme = Theme::read(&Settings::default());
        assert_eq!(theme, Theme::default());
        assert_eq!(theme.ground(), GREY.ground);
        assert_eq!(theme.current(), 0);
        for hand in [r#"{"theme": {"ground": "blue"}}"#, r#"{"theme": {"ground": 7}}"#, r#"{"theme": []}"#] {
            let settings = Settings::from_json(hand.as_bytes()).expect("parse");
            assert_eq!(Theme::read(&settings).ground(), GREY.ground, "{hand}");
        }
    }

    #[test]
    fn a_chosen_theme_round_trips_through_the_store() {
        let scratch = Scratch::new("theme");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let mut follow = Follow::new(store.clone());
        let mut theme = Theme::default();
        theme.choose(&RESEARCH_BLUE);
        store.change(|s| s.set_area(AREA, &theme).expect("serialise")).expect("write");
        assert_eq!(store.read().expect("read").get(AREA, "ground"), Some(&json!("#0047ab")));
        assert!(follow.refresh(), "a follower sees it");
        let read = Theme::read(follow.settings());
        assert_eq!((read.ground(), read.current()), (RESEARCH_BLUE.ground, 1));
        assert_eq!(store.read().expect("read").get(AREA, "custom"), None, "nothing picked, nothing kept");

        // A ground set by hand that's on no list (a [221] colour): Custom,
        // and Custom's colour.
        let hand = Settings::from_json(br##"{"theme": {"ground": "#123456"}}"##).expect("parse");
        let hand = Theme::read(&hand);
        assert_eq!((hand.current(), hand.custom()), (CUSTOM_INDEX, [0x12, 0x34, 0x56]));
    }

    #[test]
    fn custom_is_a_third_theme_and_comes_back_as_it_was_left() {
        let scratch = Scratch::new("theme-custom");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let mut follow = Follow::new(store.clone());
        let write = |change: &dyn Fn(&mut Theme)| {
            store
                .change(|s| {
                    let mut theme: Theme = s.area(AREA);
                    change(&mut theme);
                    s.set_area(AREA, &theme).expect("serialise");
                })
                .expect("write");
        };
        let read = || Theme::read(&store.read().expect("read"));

        // Custom before anything's picked: its first colour.
        assert_eq!(Theme::default().custom(), FIRST_CUSTOM);
        write(&|theme| theme.choose_custom());
        assert_eq!((read().ground(), read().current()), (FIRST_CUSTOM, CUSTOM_INDEX));

        // A colour picked: the ground, and Custom's, written.
        write(&|theme| assert!(theme.choose_hex("#8A3B2E")));
        let stored = store.read().expect("read");
        assert_eq!(stored.get(AREA, "ground"), Some(&json!("#8a3b2e")));
        assert_eq!(stored.get(AREA, "custom"), Some(&json!("#8a3b2e")));
        assert!(follow.refresh(), "a follower sees it");
        assert_eq!(Theme::read(follow.settings()).ground(), [0x8a, 0x3b, 0x2e]);

        // Grey and Research blue are as shipped, and Custom is kept.
        write(&|theme| theme.choose(&GREY));
        assert_eq!((read().ground(), read().current(), read().custom()), (GREY.ground, 0, [0x8a, 0x3b, 0x2e]));
        write(&|theme| theme.choose(&RESEARCH_BLUE));
        assert_eq!((read().ground(), read().current()), ([0x00, 0x47, 0xab], 1));
        assert_eq!(THEMES, [GREY, RESEARCH_BLUE]);
        assert_eq!((GREY.ground, RESEARCH_BLUE.ground), ([0x1a; 3], [0x00, 0x47, 0xab]));

        // Back to Custom: as it was left.
        write(&|theme| theme.choose_custom());
        assert_eq!((read().ground(), read().current()), ([0x8a, 0x3b, 0x2e], CUSTOM_INDEX));

        // Text that isn't a colour changes nothing.
        write(&|theme| assert!(!theme.choose_hex("rust")));
        assert_eq!(read().custom(), [0x8a, 0x3b, 0x2e]);
    }

    #[test]
    fn the_wash_is_ink_at_eight_percent_over_the_ground() {
        // Grey's is the base's inactive title bar, as it was.
        assert_eq!(washed(GREY.ground), [0x2b, 0x2b, 0x2a]);
        assert_eq!(washed(RESEARCH_BLUE.ground), [0x13, 0x54, 0xaf]);
        // On a light ground the wash is the dark ink's, a shade darker.
        assert_eq!(washed([0xe8, 0xe4, 0xd8]), [0xd8, 0xd4, 0xc9]);
    }

    #[test]
    fn a_colour_of_ones_own_and_its_ink() {
        let mut theme = Theme::default();
        assert!(!theme.choose_hex("leaf"), "not a colour");
        assert!(theme.choose_hex("#2E5E3A"));
        assert_eq!((theme.ground.as_deref(), theme.current()), (Some("#2e5e3a"), CUSTOM_INDEX));
        assert_eq!(ink(GREY.ground), INK);
        assert_eq!(ink(RESEARCH_BLUE.ground), INK);
        assert_eq!(ink([0xff, 0xff, 0xff]), DARK_INK);
        // The flip sits where white and black meet a grey at one contrast.
        assert!(!is_light([0x75; 3]) && is_light([0x77; 3]));
        assert!((contrast([0xff; 3], [0; 3]) - 21.0).abs() < 1e-9);
    }
}
