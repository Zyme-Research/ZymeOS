//! The `"theme"` area ([219]): the colour every Zyme window, the shell and
//! the title bars are painted on, as Settings ▸ Background's Theme writes
//! it.
//!
//! ```json
//! "theme": { "ground": "#2e5e3a", "own_colour": "#2e5e3a" }
//! ```
//!
//! A theme is its master colour, the ground: one of [`THEMES`], the short
//! list the author curates (decisions-log, 10 November 2026), or since
//! [229] the third choice, **Custom**, a colour of the person's own picked
//! in `@zyme`'s colour picker. `ground` is what everyone reads; `own_colour` is
//! Custom's colour, remembered while Grey or Research blue is the theme, so
//! Custom comes back as it was left. A ground that's none of the shipped
//! ones (a colour typed in [221]'s hex field, with no `own_colour` beside it)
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
//!
//! **The look** ([354]) sits beside the colours, as `"look"`: how every
//! Zyme window and the shell are drawn, [`Look::Original`] (absent, the
//! default, the flat desktop language) or [`Look::TightBevel`] (the metal
//! frame, keys and channels, the status rail and the Pebble icons). Written
//! only once chosen. `zyme_app::look` reads it for the apps, the shell
//! follows it at once, and [`crate::title_bars`] takes its default from it.
//! [`Look::Custom`] ([479]) is Original with its chrome drawn from a
//! theme's sheet (`zyme_app::custom_theme`, [482], [490]), the theme named
//! by `"custom"`; with none named it's Original ([490]: no theme ships to
//! stand in). A custom theme is shown
//! exactly as made until its **Tint** is switched on ([488]): then the
//! ground in use is recorded for it in `"custom_made_with"`, and its
//! pictures are re-tinted from there as the ground changes.
//!
//! ```json
//! "theme": { "ground": "#1a1a1a", "look": "tight-bevel" }
//! "theme": { "ground": "#2b241c", "look": "custom", "custom": "rust paper",
//!            "custom_made_with": { "rust paper": "#2b241c" } }
//! ```

use std::collections::BTreeMap;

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

/// One of the three looks ([354], [479]), as `zyme_app::look::Look` has them
/// (this crate's library half links no UI toolkit, so it can't name that
/// one).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Look {
    /// The flat desktop language: the default.
    #[default]
    Original,
    /// The metal frame, keys, channels, rail and Pebble icons.
    TightBevel,
    /// Original drawn from a theme's pictures ([490]).
    Custom,
}

impl Look {
    /// All three, in the order Settings offers them.
    pub const ALL: [Look; 3] = [Look::Original, Look::TightBevel, Look::Custom];

    /// The look's word in `settings.json`: `zyme_app::look::Look::key`'s.
    pub fn key(self) -> &'static str {
        match self {
            Look::Original => "original",
            Look::TightBevel => "tight-bevel",
            Look::Custom => "custom",
        }
    }

    /// Its name in Settings.
    pub fn name(self) -> &'static str {
        match self {
            Look::Original => "Original",
            Look::TightBevel => "Tight bevel",
            Look::Custom => "Custom theme",
        }
    }

    /// Whether it has Tight bevel's measures: Tight bevel alone. A custom
    /// theme is drawn over Original's ([490]).
    pub fn bevel(self) -> bool {
        self == Look::TightBevel
    }

    /// Whether the apps draw their own title bars while the switch is
    /// unset: under Tight bevel, and under a custom theme, whose title
    /// bar's picture needs them ([490]): `zyme_app::look::Look::own_title_bars`'s.
    pub fn own_title_bars(self) -> bool {
        self != Look::Original
    }
}

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// `#rrggbb`; `None` (or one that isn't a colour) is Grey.
    pub ground: Option<String>,
    /// Custom's colour, `#rrggbb`, kept while another theme is chosen;
    /// `None` until one is picked. (Stored as `"own_colour"` since [488],
    /// when `"custom"` became the custom theme's name.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_colour: Option<String>,
    /// The look's word ([354]); `None` until one is chosen, and anything
    /// but `"tight-bevel"` and `"custom"` is Original.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// The custom theme's name ([479]); `None` until one is chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
    /// The ground each custom theme's Tint was switched on with ([488]),
    /// `#rrggbb` by theme name: the one its pictures are re-tinted from.
    /// A theme with none here has Tint off, and is shown as it was made.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_made_with: BTreeMap<String, String>,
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

    /// The look: Original until another is chosen; a custom theme with
    /// none named is Original too ([490]).
    pub fn look(&self) -> Look {
        let look = Look::ALL.into_iter().find(|look| self.look.as_deref() == Some(look.key())).unwrap_or_default();
        if look == Look::Custom && self.custom.is_none() { Look::Original } else { look }
    }

    /// The custom theme: none until one is chosen.
    pub fn custom_theme(&self) -> Option<&str> {
        self.custom.as_deref()
    }

    /// Chooses the custom theme by name (the look is left as it is).
    pub fn set_custom_theme(&mut self, name: &str) {
        self.custom = Some(name.to_owned());
    }

    /// The ground the custom theme `name`'s Tint was switched on with:
    /// `None` while its Tint is off.
    pub fn made_with(&self, name: &str) -> Option<Rgb> {
        self.custom_made_with.get(name).and_then(|ground| parse_hex(ground))
    }

    /// Whether the custom theme `name` is re-tinted by the ground.
    pub fn tinted(&self, name: &str) -> bool {
        self.made_with(name).is_some()
    }

    /// Switches the custom theme's Tint ([488]): on records the ground in
    /// use now, which its pictures are re-tinted from as the ground
    /// changes; off forgets it, so the theme shows exactly as made.
    pub fn set_tint(&mut self, on: bool) {
        let Some(name) = self.custom.clone() else { return };
        if on {
            let ground = hex(self.ground());
            self.custom_made_with.insert(name, ground);
        } else {
            self.custom_made_with.remove(&name);
        }
    }

    /// A custom theme deleted: forgets its Tint, and the choice if it was
    /// the one, the look falling back to Original ([490]).
    pub fn forget_custom_theme(&mut self, name: &str) {
        self.custom_made_with.remove(name);
        if self.custom.as_deref() == Some(name) {
            self.custom = None;
            if self.look.as_deref() == Some(Look::Custom.key()) {
                self.set_look(Look::Original);
            }
        }
    }

    /// Chooses the look; written, even Original, once chosen.
    pub fn set_look(&mut self, look: Look) {
        self.look = Some(look.key().to_owned());
    }

    /// Makes `scheme` the theme.
    pub fn choose(&mut self, scheme: &Scheme) {
        self.ground = Some(hex(scheme.ground));
    }

    /// Custom's colour: the one picked, else a ground that's none of the
    /// shipped ones (one typed before [229]), else [`FIRST_CUSTOM`].
    pub fn own_colour(&self) -> Rgb {
        self.own_colour
            .as_deref()
            .and_then(parse_hex)
            .or_else(|| self.stored().filter(|ground| shipped(*ground).is_none()))
            .unwrap_or(FIRST_CUSTOM)
    }

    /// Makes Custom the theme, at its colour as last left.
    pub fn choose_custom(&mut self) {
        let own = hex(self.own_colour());
        self.ground = Some(own.clone());
        self.own_colour = Some(own);
    }

    /// Makes a colour of the person's own the theme, as the picker gives it
    /// (`#rrggbb` or `#rgb`): Custom's colour from now on. Text that isn't
    /// a colour changes nothing.
    pub fn choose_hex(&mut self, text: &str) -> bool {
        let Some(rgb) = parse_hex(text) else { return false };
        self.ground = Some(hex(rgb));
        self.own_colour = Some(hex(rgb));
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
        assert_eq!(store.read().expect("read").get(AREA, "own_colour"), None, "nothing picked, nothing kept");

        // A ground set by hand that's on no list (a [221] colour): Custom,
        // and Custom's colour.
        let hand = Settings::from_json(br##"{"theme": {"ground": "#123456"}}"##).expect("parse");
        let hand = Theme::read(&hand);
        assert_eq!((hand.current(), hand.own_colour()), (CUSTOM_INDEX, [0x12, 0x34, 0x56]));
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
        assert_eq!(Theme::default().own_colour(), FIRST_CUSTOM);
        write(&|theme| theme.choose_custom());
        assert_eq!((read().ground(), read().current()), (FIRST_CUSTOM, CUSTOM_INDEX));

        // A colour picked: the ground, and Custom's, written.
        write(&|theme| assert!(theme.choose_hex("#8A3B2E")));
        let stored = store.read().expect("read");
        assert_eq!(stored.get(AREA, "ground"), Some(&json!("#8a3b2e")));
        assert_eq!(stored.get(AREA, "own_colour"), Some(&json!("#8a3b2e")));
        assert!(follow.refresh(), "a follower sees it");
        assert_eq!(Theme::read(follow.settings()).ground(), [0x8a, 0x3b, 0x2e]);

        // Grey and Research blue are as shipped, and Custom is kept.
        write(&|theme| theme.choose(&GREY));
        assert_eq!((read().ground(), read().current(), read().own_colour()), (GREY.ground, 0, [0x8a, 0x3b, 0x2e]));
        write(&|theme| theme.choose(&RESEARCH_BLUE));
        assert_eq!((read().ground(), read().current()), ([0x00, 0x47, 0xab], 1));
        assert_eq!(THEMES, [GREY, RESEARCH_BLUE]);
        assert_eq!((GREY.ground, RESEARCH_BLUE.ground), ([0x1a; 3], [0x00, 0x47, 0xab]));

        // Back to Custom: as it was left.
        write(&|theme| theme.choose_custom());
        assert_eq!((read().ground(), read().current()), ([0x8a, 0x3b, 0x2e], CUSTOM_INDEX));

        // Text that isn't a colour changes nothing.
        write(&|theme| assert!(!theme.choose_hex("rust")));
        assert_eq!(read().own_colour(), [0x8a, 0x3b, 0x2e]);
    }

    #[test]
    fn the_look_is_original_until_chosen() {
        let scratch = Scratch::new("theme-look");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        assert_eq!(Theme::read(&Settings::default()).look(), Look::Original, "nothing saved");
        for hand in
            [r#"{"theme": {"look": "bevel"}}"#, r#"{"theme": {"look": 1}}"#, r#"{"theme": {"look": "original"}}"#]
        {
            let settings = Settings::from_json(hand.as_bytes()).expect("parse");
            assert_eq!(Theme::read(&settings).look(), Look::Original, "{hand}");
        }
        // Choosing a colour writes no look.
        let mut theme = Theme::default();
        theme.choose(&RESEARCH_BLUE);
        store.change(|s| s.set_area(AREA, &theme).expect("serialise")).expect("write");
        assert_eq!(store.read().expect("read").get(AREA, "look"), None, "not written until chosen");
        // Each way, beside the colour, which it leaves alone.
        for look in [Look::TightBevel, Look::Custom, Look::Original] {
            store
                .change(|s| {
                    let mut theme: Theme = s.area(AREA);
                    theme.set_look(look);
                    if look == Look::Custom {
                        theme.set_custom_theme("paper");
                    }
                    s.set_area(AREA, &theme).expect("serialise");
                })
                .expect("write");
            let stored = store.read().expect("read");
            assert_eq!(stored.get(AREA, "look"), Some(&json!(look.key())));
            assert_eq!(stored.get(AREA, "ground"), Some(&json!("#0047ab")));
            assert_eq!(Theme::read(&stored).look(), look);
        }
        assert_eq!(Look::ALL.map(Look::name), ["Original", "Tight bevel", "Custom theme"]);
        assert!(!Look::Custom.bevel() && Look::TightBevel.bevel(), "a custom theme measures as Original ([490])");
        assert!(Look::Custom.own_title_bars() && !Look::Original.own_title_bars(), "but keeps its own title bars");
        // The custom theme: none until one is chosen, and with none the
        // custom look is Original ([490]).
        assert_eq!(Theme::default().custom_theme(), None);
        let unnamed = Theme { look: Some(Look::Custom.key().to_owned()), ..Theme::default() };
        assert_eq!(unnamed.look(), Look::Original);
        let mut theme = Theme::read(&store.read().expect("read"));
        theme.set_custom_theme("paper");
        store.change(|s| s.set_area(AREA, &theme).expect("serialise")).expect("write");
        assert_eq!(store.read().expect("read").get(AREA, "custom"), Some(&json!("paper")));
        // Tint ([488]): off until switched on, shown as made; on records
        // the ground in use, kept when the ground changes; off forgets it.
        assert!(!theme.tinted("paper") && theme.made_with("paper").is_none(), "off by default");
        theme.set_tint(true);
        assert_eq!(theme.made_with("paper"), Some([0x00, 0x47, 0xab]));
        theme.choose(&GREY);
        theme.set_look(Look::Custom);
        assert_eq!(theme.made_with("paper"), Some([0x00, 0x47, 0xab]), "kept");
        assert_eq!(theme.made_with("ink"), None, "per theme");
        store.change(|s| s.set_area(AREA, &theme).expect("serialise")).expect("write");
        assert_eq!(store.read().expect("read").get(AREA, "custom_made_with"), Some(&json!({"paper": "#0047ab"})));
        theme.set_tint(false);
        assert!(!theme.tinted("paper"));
        // A theme deleted is forgotten, and the look falls back to
        // Original ([490]).
        theme.set_tint(true);
        theme.forget_custom_theme("paper");
        assert_eq!((theme.custom_theme(), theme.made_with("paper")), (None, None));
        assert_eq!((theme.look(), theme.look.as_deref()), (Look::Original, Some("original")));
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
