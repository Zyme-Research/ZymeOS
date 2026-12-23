//! The wallpaper, as Settings ▸ Background sets it ([147]): a plain colour
//! (the theme's ground until one is chosen) or a picture of the person's
//! fitted to the screen, with ZymeOS's logo centred over it unless it's
//! switched off ([217]), read from `settings.json`'s `"background"` area
//! (`zyme_settings::background`). The theme's ground ([219], the
//! `"theme"` area) is followed from the same file: the shell's windows take
//! it, and so does the plain colour until one is chosen. So is the bars'
//! opacity ([243], the `"transparency"` area): their ground drawn at it
//! over the wallpaper, solid until one is chosen; and with Bars Blur on
//! ([304]) the wallpaper's strip under each bar is blurred once, on the same
//! thread, for the bar to draw under its ground (`crate::frost`).
//!
//! [`Follower`] follows the file the way `zyme-session` does (a `stat` on
//! each poll, re-read when its mtime, size or inode moves) and says when
//! what's drawn has changed: the background itself, the logo, or, for a
//! picture, the screen's size. A picture is decoded and fitted at the
//! screen's size in physical pixels off the UI thread ([`render`]); the UI
//! then draws it 1:1 over the colour, which shows wherever the picture
//! doesn't reach, and the logo (embedded in the shell) over both. The logo
//! is Light or Dark, which the UI draws, or Glass ([238]), which can't be
//! drawn over what's under it without reading it: the background is
//! flattened at the screen's size and the glass logo worked into it once
//! (`crate::glass`), on the same thread, and the UI draws that 1:1 with no
//! logo of its own.
//!
//! Each display but the main one shows the same background with no logo
//! ([552]), fitted to its own size: [`Follower::measure_elsewhere`] says
//! which there are, and one request covers them all, so a picture is
//! decoded once however many displays there are and fitted once for each
//! size.

use std::path::Path;

use image::imageops::{self, FilterType};
use zyme_settings::background::{AREA, Background, Drawn, Fit, Ground, LogoLook, LogoSize, Rgb};
use zyme_settings::desktop::Desktop;
use zyme_settings::displays::Displays;
use zyme_settings::keys::Keys;
use zyme_settings::taskbar::Taskbar;
use zyme_settings::theme::{GREY, Look, Theme};
use zyme_settings::transparency::Transparency;
use zyme_settings::{Follow, Store};
use zyme_thumbs::RgbaImage;

use crate::frost::{Frost, Strips};

/// What to draw, at which size; `generation` orders requests, so a slow
/// decode finishing after a newer choice is dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub generation: u64,
    pub drawn: Drawn,
    /// The screen in physical pixels: with several displays, the main one.
    pub size: (u32, u32),
    /// The other displays' sizes, each once.
    pub elsewhere: Vec<(u32, u32)>,
    /// The bars to frost ([304]): the strips of the wallpaper under them
    /// are blurred too. `None` while Bars Blur is off or the bars solid.
    pub frost: Option<Strips>,
}

impl Request {
    /// Too slow for the UI thread: a picture to decode, glass to work out,
    /// or the bars' strips to blur.
    pub fn heavy(&self) -> bool {
        matches!(self.drawn.ground, Ground::Picture { .. }) || self.drawn.glass() || self.frost.is_some()
    }
}

/// The wallpaper on a display other than the main one, as the UI has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elsewhere {
    /// Its own for as long as the shell runs: a display unplugged and
    /// plugged in again has a new one, so it's drawn even at the same size.
    pub id: u64,
    /// In physical pixels; nothing until the compositor has said.
    pub size: (u32, u32),
}

/// The sizes to fit the background to for the other displays: each once,
/// those with no size yet left out.
fn sizes(elsewhere: &[Elsewhere]) -> Vec<(u32, u32)> {
    let mut sizes = Vec::new();
    for &Elsewhere { size, .. } in elsewhere {
        if size.0 > 0 && size.1 > 0 && !sizes.contains(&size) {
            sizes.push(size);
        }
    }
    sizes
}

/// What a request was made from: the same again asks for nothing.
type Asked = (Drawn, (u32, u32), Option<Strips>, Vec<Elsewhere>);

/// The settings, followed, and what was last asked to be drawn.
#[derive(Debug)]
pub struct Follower {
    follow: Option<Follow>,
    last: Option<Asked>,
    /// The bars as the UI lays them out ([`Follower::measure`]).
    strips: Strips,
    /// The other displays ([`Follower::measure_elsewhere`]).
    elsewhere: Vec<Elsewhere>,
    generation: u64,
}

/// The look stored now ([354]), read once before the session's bars are
/// placed, as their heights are the look's: Original with no store.
#[cfg(target_os = "linux")]
pub fn stored_look() -> Look {
    Store::open()
        .and_then(|store| store.read().ok())
        .map_or(Look::Original, |settings| shown_look(&Theme::read(&settings)))
}

/// The look the theme area asks for, as the apps read it
/// (`zyme_app::look::stored`): a custom theme not installed is Original
/// ([490]).
fn shown_look(theme: &Theme) -> Look {
    match theme.look() {
        Look::Custom if theme.custom_theme().and_then(zyme_app::custom_theme::find).is_none() => Look::Original,
        look => look,
    }
}

impl Follower {
    /// Follows `store`; with none (no config folder) it's the defaults.
    pub fn new(store: Option<Store>) -> Follower {
        Follower {
            follow: store.map(Follow::new),
            last: None,
            strips: Strips::default(),
            elsewhere: Vec::new(),
            generation: 0,
        }
    }

    /// The background as stored now.
    fn background(&self) -> Background {
        self.follow.as_ref().map(|follow| follow.settings().area::<Background>(AREA)).unwrap_or_default()
    }

    /// The theme's ground as stored now: Grey's with none.
    pub fn ground(&self) -> Rgb {
        self.follow.as_ref().map_or(GREY.ground, |follow| Theme::read(follow.settings()).ground())
    }

    /// The look as stored now ([354]): Original with none.
    pub fn look(&self) -> Look {
        self.follow.as_ref().map_or(Look::Original, |follow| shown_look(&Theme::read(follow.settings())))
    }

    /// The Custom theme as stored now ([479]), none while none is named
    /// ([489]), and the ground its Tint was switched on with, if it was
    /// ([482], [488]).
    pub fn custom_theme(&self) -> Option<(String, Option<[u8; 3]>)> {
        let theme = Theme::read(self.follow.as_ref()?.settings());
        let name = theme.custom_theme()?;
        Some((name.to_owned(), theme.made_with(name)))
    }

    /// The transparency as stored now: the defaults with none.
    fn transparency(&self) -> Transparency {
        self.follow.as_ref().map(|follow| Transparency::read(follow.settings())).unwrap_or_default()
    }

    /// The bars' opacity in percent as stored now ([243]): solid with none.
    pub fn bars(&self) -> u8 {
        self.transparency().bars()
    }

    /// The apps pinned to the taskbar as stored now ([307]), `.desktop` ids
    /// in the order pinned: none with no store.
    pub fn pins(&self) -> Vec<String> {
        self.follow.as_ref().map(|follow| Taskbar::read(follow.settings()).pins).unwrap_or_default()
    }

    /// The apps pinned to the desktop as stored now ([511]), `.desktop` ids
    /// in the order added: none with no store.
    pub fn desktop_pins(&self) -> Vec<String> {
        self.follow.as_ref().map(|follow| Desktop::read(follow.settings()).pins).unwrap_or_default()
    }

    /// The session's binds as stored now, for the Keys sheet ([393]): the
    /// base's with no store.
    pub fn keys(&self) -> Keys {
        self.follow.as_ref().map(|follow| Keys::read(follow.settings())).unwrap_or_default()
    }

    /// The output chosen as primary in Settings ▸ Displays as stored now
    /// ([372]): the session's panels go on it while it's present. None with
    /// no store or none chosen.
    pub fn primary(&self) -> Option<String> {
        self.follow.as_ref().and_then(|follow| Displays::read(follow.settings()).primary)
    }

    /// The store followed, for the shell's own writes to it (the pins).
    pub fn store(&self) -> Option<&Store> {
        self.follow.as_ref().map(Follow::store)
    }

    /// The bars' heights and the blur's radius in physical pixels, as the
    /// UI lays the bars out now: what the next poll frosts them at ([304]).
    pub fn measure(&mut self, strips: Strips) {
        self.strips = strips;
    }

    /// The displays other than the main one as they are now ([552]): what
    /// the next poll draws the background for too. One come, gone or at a
    /// new size asks again.
    pub fn measure_elsewhere(&mut self, elsewhere: Vec<Elsewhere>) {
        self.elsewhere = elsewhere;
    }

    /// Called on a short tick with the screen's size: a request when what's
    /// drawn should change (the first poll always asks). A picture, the
    /// logo as glass, or the bars' frost ([304]: Bars Blur on and the bars
    /// less than solid) waits for a screen with a size, and the frost for
    /// the bars' own; the rest don't depend on it. The bars' opacity alone
    /// moving between two see-through values asks for nothing: the strips
    /// are the same under any ground.
    pub fn poll(&mut self, size: (u32, u32)) -> Option<Request> {
        if let Some(follow) = &mut self.follow {
            follow.refresh();
        }
        let drawn = self.background().drawn(self.ground());
        let frost = self.transparency().bars_frosted().then_some(self.strips);
        let sized = matches!(drawn.ground, Ground::Picture { .. }) || drawn.glass() || frost.is_some();
        if sized && (size.0 == 0 || size.1 == 0) || frost.is_some_and(|strips| strips.is_empty()) {
            return None;
        }
        let key = (drawn, if sized { size } else { (0, 0) }, frost, self.elsewhere.clone());
        if self.last.as_ref() == Some(&key) {
            return None;
        }
        self.generation += 1;
        let request = Request {
            generation: self.generation,
            drawn: key.0.clone(),
            size,
            elsewhere: sizes(&self.elsewhere),
            frost,
        };
        self.last = Some(key);
        Some(request)
    }
}

/// What the UI shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub painted: Painted,
    /// The logo, centred over what's painted, its size ([221]) and its
    /// look ([238]): Glass is already in what's painted, so the UI draws
    /// no logo of its own over it.
    pub logo: bool,
    pub logo_size: LogoSize,
    pub logo_look: LogoLook,
    /// The wallpaper under each bar, blurred ([304]), when the request
    /// asked for it: what's painted, glass and all. A Light or Dark logo is
    /// the UI's and isn't in it; it sits mid-screen, clear of the bars on
    /// any screen (it would reach them only in a window a few logos tall).
    pub frost: Option<Frost>,
    /// The other displays' sizes with what's painted there: never a logo,
    /// glass included. A size that shows just what the main one does isn't
    /// here ([`Shown::on`]).
    pub elsewhere: Vec<((u32, u32), Painted)>,
}

impl Shown {
    /// What's painted on another display of `size`: its own, or the
    /// main one's when they're the same. None for a size this wasn't rendered for (it changed since,
    /// and has been asked for again), unless a colour, which fits any.
    pub fn on(&self, size: (u32, u32)) -> Option<&Painted> {
        let own = self.elsewhere.iter().find(|(at, _)| *at == size).map(|(_, painted)| painted);
        own.or_else(|| match &self.painted {
            _ if self.logo && self.logo_look == LogoLook::Glass => None,
            Painted::Picture { pixels, .. } => (pixels.dimensions() == size).then_some(&self.painted),
            Painted::Colour(_) => Some(&self.painted),
        })
    }
}

/// The colour, or a picture rendered over it.
#[derive(Debug, Clone, PartialEq)]
pub enum Painted {
    Colour(Rgb),
    /// At the screen's size, clear where the picture doesn't reach, over
    /// the colour.
    Picture {
        pixels: RgbaImage,
        colour: Rgb,
    },
}

/// Decodes and fits a request's picture, works the logo into it as glass,
/// and blurs the strips under the bars when they're frosted (heavy: run it
/// off the UI thread, [`Request::heavy`]). A picture that can't be read
/// leaves the colour alone.
pub fn render(request: &Request) -> Shown {
    let drawn = &request.drawn;
    // Decoded once, whatever the displays, and let go when they're fitted.
    let picture = match &drawn.ground {
        Ground::Colour(_) => None,
        Ground::Picture { path, .. } => {
            let picture = decode(path);
            if picture.is_none() {
                eprintln!("zyme-shell: can't read the background {}: showing its colour", path.display());
            }
            picture
        }
    };
    let paint = |size: (u32, u32)| match (&drawn.ground, &picture) {
        (Ground::Picture { fit, colour, .. }, Some(picture)) => {
            Painted::Picture { pixels: compose(picture, *fit, size), colour: *colour }
        }
        (Ground::Colour(rgb) | Ground::Picture { colour: rgb, .. }, _) => Painted::Colour(*rgb),
    };
    let painted = paint(request.size);
    // Glass is worked into the main display's alone, so another of its size
    // can't share it.
    let elsewhere = request.elsewhere.iter().filter(|size| **size != request.size || drawn.glass());
    let elsewhere =
        elsewhere.map(|&size| (size, if size == request.size { painted.clone() } else { paint(size) })).collect();
    let mut shown = Shown {
        painted,
        logo: drawn.logo,
        logo_size: drawn.logo_size,
        logo_look: drawn.logo_look,
        frost: None,
        elsewhere,
    };
    if drawn.glass() {
        let mut canvas = flatten(&shown.painted, request.size);
        if crate::glass::apply(&mut canvas, drawn.logo_size).is_some() {
            shown.painted = Painted::Picture { pixels: canvas, colour: colour(&shown.painted) };
        } else {
            eprintln!("zyme-shell: can't work the logo out as glass: drawing it light");
            shown.logo_look = LogoLook::Light;
        }
    }
    // Last, so glass is under the frost as it is under the bars.
    shown.frost = request.frost.map(|strips| crate::frost::frost(&flatten(&shown.painted, request.size), strips));
    shown
}

/// The colour under what's painted.
fn colour(painted: &Painted) -> Rgb {
    match painted {
        Painted::Colour(rgb) | Painted::Picture { colour: rgb, .. } => *rgb,
    }
}

/// What's painted as one opaque screen-sized picture: the colour, with the
/// picture (if any) over it.
pub fn flatten(painted: &Painted, size: (u32, u32)) -> RgbaImage {
    let [r, g, b] = colour(painted);
    let mut canvas = RgbaImage::from_pixel(size.0, size.1, image::Rgba([r, g, b, 255]));
    if let Painted::Picture { pixels, .. } = painted {
        imageops::overlay(&mut canvas, pixels, 0, 0);
    }
    canvas
}

/// The rasters Files and Look read, and a `.zyme` flattened: the
/// thumbnailer's decoder.
fn decode(path: &Path) -> Option<RgbaImage> {
    zyme_thumbs::picture(path)
}

/// Where a picture goes on the screen: its top left (off the screen when
/// it's cropped) and the size it's drawn at, in physical pixels. A tile is
/// its first copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

/// Places a `picture`-sized image on a `screen`-sized one by `fit`.
pub fn place(fit: Fit, picture: (u32, u32), screen: (u32, u32)) -> Placement {
    let (pw, ph) = (f64::from(picture.0.max(1)), f64::from(picture.1.max(1)));
    let (sw, sh) = (f64::from(screen.0), f64::from(screen.1));
    let scale = match fit {
        Fit::Fill => (sw / pw).max(sh / ph),
        Fit::Fit => (sw / pw).min(sh / ph),
        Fit::Centre | Fit::Tile => 1.0,
    };
    // Rounded, never under a pixel; Fill rounds up so no edge shows.
    let side = |length: f64| {
        let scaled = length * scale;
        let rounded = if fit == Fit::Fill { scaled.ceil() } else { scaled.round() };
        rounded.clamp(1.0, f64::from(u32::MAX)) as u32
    };
    let (width, height) = (side(pw), side(ph));
    if fit == Fit::Tile {
        return Placement { x: 0, y: 0, width, height };
    }
    let centre = |screen: u32, drawn: u32| (i64::from(screen) - i64::from(drawn)) / 2;
    Placement { x: centre(screen.0, width), y: centre(screen.1, height), width, height }
}

/// The picture fitted onto a clear screen-sized image.
pub fn compose(picture: &RgbaImage, fit: Fit, screen: (u32, u32)) -> RgbaImage {
    let mut canvas = RgbaImage::new(screen.0, screen.1);
    let at = place(fit, picture.dimensions(), screen);
    let resized;
    let drawn = if (at.width, at.height) == picture.dimensions() {
        picture
    } else {
        resized = imageops::resize(picture, at.width, at.height, FilterType::CatmullRom);
        &resized
    };
    if fit == Fit::Tile {
        for y in (0..screen.1).step_by(at.height.max(1) as usize) {
            for x in (0..screen.0).step_by(at.width.max(1) as usize) {
                imageops::replace(&mut canvas, drawn, i64::from(x), i64::from(y));
            }
        }
    } else {
        imageops::replace(&mut canvas, drawn, at.x, at.y);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use image::Rgba;
    use zyme_settings::background::Kind;

    use super::*;

    /// A folder of its own for a `settings.json` and pictures, gone after.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-shell-wallpaper-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.join("zyme").join(zyme_settings::store::FILE))
        }

        fn set(&self, change: impl FnOnce(&mut Background)) {
            self.store()
                .change(|settings| {
                    let mut background: Background = settings.area(AREA);
                    change(&mut background);
                    settings.set_area(AREA, &background).expect("serialise");
                })
                .expect("write");
        }
    }

    /// The Keys sheet's binds ([393]): the base's until Settings writes
    /// one, then the one written, on the next poll, with no restart.
    #[test]
    fn the_session_binds_are_followed() {
        use zyme_settings::keys::{AREA, Combo, bind};

        let scratch = Scratch::new("keys");
        let mut follower = Follower::new(Some(scratch.store()));
        let files = bind("files").expect("a bind");
        assert_eq!(follower.keys().combo(files).label(), "Super+E", "the base's");
        scratch
            .store()
            .change(|settings| {
                let mut keys = Keys::default();
                keys.set("files", &Combo::parse("<super> <shift> KEY_F").expect("a combo"));
                settings.set_area(AREA, &keys).expect("serialise");
            })
            .expect("write");
        follower.poll((1920, 1080));
        assert_eq!(follower.keys().combo(files).label(), "Super+Shift+F", "taken on the next poll");
        assert_eq!(Follower::new(None).keys(), Keys::default(), "no store: the base's");
    }

    #[test]
    fn the_primary_display_is_followed() {
        let scratch = Scratch::new("primary");
        let mut follower = Follower::new(Some(scratch.store()));
        assert_eq!(follower.primary(), None, "none chosen");
        let choose = |primary: Option<&str>| {
            scratch
                .store()
                .change(|settings| {
                    let displays = Displays { primary: primary.map(str::to_owned), ..Displays::default() };
                    settings.set_area(zyme_settings::displays::AREA, &displays).expect("serialise");
                })
                .expect("write");
        };
        choose(Some("HDMI-A-1"));
        follower.poll((1920, 1080));
        assert_eq!(follower.primary().as_deref(), Some("HDMI-A-1"), "a choice is taken on the next poll");
        choose(Some("eDP-1"));
        follower.poll((1920, 1080));
        assert_eq!(follower.primary().as_deref(), Some("eDP-1"), "and a new one");
        choose(None);
        follower.poll((1920, 1080));
        assert_eq!(follower.primary(), None, "cleared");
        assert_eq!(Follower::new(None).primary(), None, "no store");
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
    const CLEAR: Rgba<u8> = Rgba([0, 0, 0, 0]);

    /// A picture `w` by `h`, red with a blue first column, written as PNG.
    fn picture(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, _| if x == 0 { Rgba([0, 0, 255, 255]) } else { RED })
    }

    #[test]
    fn the_wallpaper_follows_a_changed_settings_file() {
        let scratch = Scratch::new("follow");
        let mut follower = Follower::new(Some(scratch.store()));
        let first = follower.poll((1920, 1080)).expect("the first poll asks");
        assert_eq!(
            first.drawn,
            Drawn {
                ground: Ground::Colour(zyme_settings::background::GROUND),
                logo: true,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light
            },
            "nothing saved: the ground with the logo"
        );
        assert_eq!(
            render(&first),
            Shown {
                painted: Painted::Colour([0x1a, 0x1a, 0x1a]),
                logo: true,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light,
                frost: None,
                elsewhere: Vec::new()
            }
        );
        assert_eq!(follower.poll((1920, 1080)), None, "nothing changed");
        assert_eq!(follower.poll((1280, 800)), None, "a colour doesn't depend on the size");

        scratch.set(|b| {
            b.choose_colour("#3d3f3b");
        });
        let colour = follower.poll((1920, 1080)).expect("a new colour");
        assert_eq!(colour.drawn.ground, Ground::Colour([0x3d, 0x3f, 0x3b]));
        assert!(colour.generation > first.generation);

        scratch.set(|b| b.logo = false);
        let plain = follower.poll((1920, 1080)).expect("the logo switched off");
        assert_eq!(
            render(&plain),
            Shown {
                painted: Painted::Colour([0x3d, 0x3f, 0x3b]),
                logo: false,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light,
                frost: None,
                elsewhere: Vec::new()
            }
        );
        scratch.set(|b| b.logo = true);
        assert!(render(&follower.poll((1920, 1080)).expect("and on again")).logo);
        // Its size, each followed ([221]).
        for size in [LogoSize::Small, LogoSize::Large, LogoSize::Medium] {
            scratch.set(|b| b.logo_size = size);
            assert_eq!(render(&follower.poll((1920, 1080)).expect("a new size")).logo_size, size);
        }

        let path = scratch.0.join("dunes.png");
        picture(40, 20).save(&path).expect("png");
        scratch.set(|b| b.choose_picture(&path));
        assert_eq!(follower.poll((0, 0)), None, "a picture waits for the screen's size");
        let request = follower.poll((200, 100)).expect("the picture");
        assert_eq!(
            request.drawn,
            Drawn {
                ground: Ground::Picture { path: path.clone(), fit: Fit::Fill, colour: [0x3d, 0x3f, 0x3b] },
                logo: true,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light
            }
        );
        assert_eq!(request.size, (200, 100));

        // The logo over a picture, off and on.
        scratch.set(|b| b.logo = false);
        let bare = follower.poll((200, 100)).expect("the logo switched off");
        let shown = render(&bare);
        assert!(!shown.logo);
        assert!(matches!(shown.painted, Painted::Picture { .. }), "the picture stays");
        scratch.set(|b| b.logo = true);
        assert!(render(&follower.poll((200, 100)).expect("and on again")).logo);
        assert!(follower.poll((300, 100)).is_some(), "a picture is fitted again at a new size");

        // Only the page's recent list moving: nothing new to draw.
        scratch.set(|b| b.recent.push(PathBuf::from("/elsewhere.png")));
        assert_eq!(follower.poll((300, 100)), None);

        scratch.set(|b| b.fit = Fit::Tile);
        let tiled = follower.poll((300, 100)).expect("a new fit");
        let Painted::Picture { pixels, colour } = render(&tiled).painted else { panic!("a picture") };
        assert_eq!(pixels.dimensions(), (300, 100));
        assert_eq!(colour, [0x3d, 0x3f, 0x3b]);
        assert_eq!(*pixels.get_pixel(40, 20), Rgba([0, 0, 255, 255]), "the second tile's first column");
    }

    #[test]
    fn the_bars_opacity_is_followed_and_solid_until_chosen() {
        use zyme_settings::transparency::{self, Transparency};
        let scratch = Scratch::new("bars");
        assert_eq!(Follower::new(None).bars(), 100, "no config folder: solid");
        let mut follower = Follower::new(Some(scratch.store()));
        follower.poll((1920, 1080));
        assert_eq!(follower.bars(), 100, "nothing saved: solid");
        let set = |percent: f32| {
            scratch
                .store()
                .change(|settings| {
                    let mut chosen = Transparency::read(settings);
                    chosen.set_bars(percent);
                    settings.set_area(transparency::AREA, &chosen).expect("serialise");
                })
                .expect("write");
        };
        set(70.0);
        assert_eq!(follower.poll((1920, 1080)), None, "the wallpaper itself doesn't change");
        assert_eq!(follower.bars(), 70, "followed on the next poll");
        set(10.0);
        follower.poll((1920, 1080));
        assert_eq!(follower.bars(), 50, "never below half");
    }

    /// Bars Blur ([304]): the strips under the bars are asked for only with
    /// the switch on and the bars see-through, made from what's painted,
    /// and made again when the background, the screen or the bars change;
    /// off or solid, there are none.
    #[test]
    fn the_bars_frost_follows_the_switch_the_opacity_and_the_background() {
        use zyme_settings::transparency::{self, Transparency};
        let scratch = Scratch::new("frost");
        let change = |edit: &dyn Fn(&mut Transparency)| {
            scratch
                .store()
                .change(|settings| {
                    let mut chosen = Transparency::read(settings);
                    edit(&mut chosen);
                    settings.set_area(transparency::AREA, &chosen).expect("serialise");
                })
                .expect("write");
        };
        let strips = Strips { top: 44, bottom: 44, radius: 12 };
        let mut follower = Follower::new(Some(scratch.store()));
        follower.measure(strips);
        let first = follower.poll((640, 360)).expect("the first poll asks");
        assert_eq!((first.frost, first.heavy()), (None, false), "nothing saved: no frost, drawn at once");
        assert_eq!(render(&first).frost, None);

        // The switch alone, the bars solid: nothing to see, nothing made.
        change(&|t| t.set_bars_blur(true));
        assert_eq!(follower.poll((640, 360)), None, "solid bars: the switch does nothing");
        // See-through with the switch off: as [243] has them.
        change(&|t| {
            t.set_bars_blur(false);
            t.set_bars(70.0);
        });
        assert_eq!(follower.poll((640, 360)), None, "see-through, not frosted");

        // On and see-through: the strips, off the UI thread, over a colour too.
        change(&|t| t.set_bars_blur(true));
        assert_eq!(follower.poll((0, 0)), None, "the frost waits for the screen's size");
        let frosted = follower.poll((640, 360)).expect("frosted");
        assert_eq!((frosted.frost, frosted.heavy()), (Some(strips), true));
        let shown = render(&frosted);
        let [r, g, b] = GREY.ground;
        let made = shown.frost.expect("the strips");
        assert_eq!((made.top.dimensions(), made.bottom.dimensions()), ((640, 44), (640, 44)));
        assert!(
            made.top.pixels().chain(made.bottom.pixels()).all(|p| *p == Rgba([r, g, b, 255])),
            "the colour, opaque"
        );
        assert_eq!(shown.painted, Painted::Colour(GREY.ground), "the wallpaper itself is as it was");
        assert_eq!(follower.poll((640, 360)), None, "nothing changed: nothing is made again");

        // The opacity moving between see-through values: the same strips.
        change(&|t| t.set_bars(55.0));
        assert_eq!(follower.poll((640, 360)), None, "the ground over them is the UI's");
        assert_eq!(follower.bars(), 55);

        // A new screen size, the bars at a new scale, a new background: again.
        assert!(follower.poll((800, 450)).is_some(), "a new screen size");
        let doubled = Strips { top: 88, bottom: 88, radius: 24 };
        follower.measure(doubled);
        assert_eq!(follower.poll((800, 450)).expect("the bars' own size").frost, Some(doubled));
        follower.measure(strips);
        follower.poll((800, 450));
        scratch.set(|b| {
            b.choose_colour("#3d3f3b");
        });
        let coloured = render(&follower.poll((800, 450)).expect("a new colour"));
        assert_eq!(*coloured.frost.expect("the strips").top.get_pixel(0, 0), Rgba([0x3d, 0x3f, 0x3b, 255]));

        // A picture: red above, blue below, so each bar has its own under it,
        // and a change of picture is followed.
        let path = scratch.0.join("halves.png");
        RgbaImage::from_fn(80, 45, |_, y| if y < 22 { RED } else { Rgba([0, 0, 255, 255]) }).save(&path).expect("png");
        scratch.set(|b| b.choose_picture(&path));
        let pictured = render(&follower.poll((800, 450)).expect("the picture"));
        let made = pictured.frost.expect("the strips");
        assert_eq!(made.top.dimensions(), (800, 44));
        assert_eq!(*made.top.get_pixel(400, 10), RED, "the wallpaper's own strip under the top bar");
        assert_eq!(*made.bottom.get_pixel(400, 30), Rgba([0, 0, 255, 255]), "and under the taskbar");
        let other = scratch.0.join("green.png");
        RgbaImage::from_pixel(80, 45, Rgba([0, 200, 0, 255])).save(&other).expect("png");
        scratch.set(|b| b.choose_picture(&other));
        let changed = render(&follower.poll((800, 450)).expect("another picture"));
        assert_eq!(*changed.frost.expect("the strips").top.get_pixel(400, 10), Rgba([0, 200, 0, 255]));

        // Glass is in what's frosted; a fit that leaves the colour round the
        // picture is frosted flattened onto it, never clear.
        scratch.set(|b| {
            b.fit = Fit::Centre;
            b.logo_look = LogoLook::Glass;
        });
        let centred = render(&follower.poll((800, 450)).expect("centred, glass"));
        assert_eq!(*centred.frost.expect("the strips").top.get_pixel(0, 0), Rgba([0x3d, 0x3f, 0x3b, 255]));

        // The bars not laid out yet: wait rather than frost nothing.
        follower.measure(Strips::default());
        assert_eq!(follower.poll((800, 450)), None, "no bars to frost yet");
        follower.measure(strips);
        assert_eq!(follower.poll((800, 450)), None, "as they were: nothing new");

        // Off again, and solid again: the strips go, the picture stays.
        change(&|t| t.set_bars_blur(false));
        let off = follower.poll((800, 450)).expect("switched off");
        assert_eq!(off.frost, None);
        let shown = render(&off);
        assert!(shown.frost.is_none() && matches!(shown.painted, Painted::Picture { .. }));
        change(&|t| t.set_bars_blur(true));
        assert!(follower.poll((800, 450)).expect("on again").frost.is_some());
        change(&|t| t.set_bars(100.0));
        assert_eq!(follower.poll((800, 450)).expect("solid").frost, None, "solid bars: no strips kept");
        assert_eq!(Follower::new(None).poll((800, 450)).expect("no config folder").frost, None);
    }

    #[test]
    fn the_wallpaper_follows_the_logo_look() {
        let scratch = Scratch::new("look");
        let mut follower = Follower::new(Some(scratch.store()));
        let first = follower.poll((1920, 1080)).expect("the first poll asks");
        assert_eq!(first.drawn.logo_look, LogoLook::Light, "nothing saved: Light, as it always was");
        assert!(!first.heavy(), "a colour with a light logo is drawn at once");

        scratch.set(|b| b.logo_look = LogoLook::Dark);
        let dark = follower.poll((1920, 1080)).expect("Dark");
        assert!(!dark.heavy());
        let shown = render(&dark);
        assert_eq!((shown.logo_look, shown.painted), (LogoLook::Dark, Painted::Colour(GREY.ground)));

        // Glass over a colour: worked out at the screen's size, so it waits
        // for one and is worked out again at a new one.
        scratch.set(|b| b.logo_look = LogoLook::Glass);
        assert_eq!(follower.poll((0, 0)), None, "glass waits for the screen's size");
        let glass = follower.poll((320, 180)).expect("Glass");
        assert!(glass.heavy(), "off the UI thread");
        let shown = render(&glass);
        assert_eq!(shown.logo_look, LogoLook::Glass);
        let Painted::Picture { pixels, colour } = &shown.painted else { panic!("baked into a picture") };
        assert_eq!((pixels.dimensions(), *colour), ((320, 180), GREY.ground));
        let [r, g, b] = GREY.ground;
        assert_eq!(*pixels.get_pixel(0, 0), Rgba([r, g, b, 255]), "the colour round it, untouched");
        assert!(pixels.pixels().any(|p| *p != Rgba([r, g, b, 255])), "and the logo in it");
        assert_eq!(follower.poll((320, 180)), None, "nothing changed");
        assert!(follower.poll((640, 360)).is_some(), "a new screen size, worked out again");

        // Every size, and off and on, with Glass.
        for size in [LogoSize::Small, LogoSize::Large, LogoSize::Medium] {
            scratch.set(|b| b.logo_size = size);
            let request = follower.poll((640, 360)).expect("a new size");
            assert_eq!((request.drawn.logo_size, request.heavy()), (size, true));
        }
        scratch.set(|b| b.logo = false);
        let off = follower.poll((640, 360)).expect("the logo off");
        assert!(!off.heavy(), "no logo, no glass");
        assert_eq!(render(&off).painted, Painted::Colour(GREY.ground));
        scratch.set(|b| b.logo = true);

        // Glass over a picture in a fit that leaves the colour round it.
        let path = scratch.0.join("dunes.png");
        picture(400, 100).save(&path).expect("png");
        scratch.set(|b| {
            b.choose_picture(&path);
            b.fit = Fit::Centre;
        });
        let over = follower.poll((640, 360)).expect("the picture");
        let Painted::Picture { pixels, .. } = render(&over).painted else { panic!("a picture") };
        assert_eq!(*pixels.get_pixel(0, 0), Rgba([r, g, b, 255]), "flattened onto the colour");
        assert_eq!(*pixels.get_pixel(130, 140), RED, "the picture where the logo isn't");

        // And back to Light: the picture, clear round it, as before.
        scratch.set(|b| b.logo_look = LogoLook::Light);
        let light = follower.poll((640, 360)).expect("Light again");
        let Painted::Picture { pixels, .. } = render(&light).painted else { panic!("a picture") };
        assert_eq!(*pixels.get_pixel(0, 0), CLEAR);
    }

    /// The issue's bound ([238]): glass at 1920 × 1080 with the large logo,
    /// over a colour and over a picture filling the screen, well under a
    /// second in a release build (the bound is held there; a debug build,
    /// the shell's own code unoptimised, only prints). The time is what
    /// glass adds to the render without it. Printed with `--nocapture`;
    /// the release build's figure is in `core/shell.md`.
    #[test]
    fn glass_at_full_hd_with_the_large_logo_is_quick() {
        use std::time::Instant;
        let scratch = Scratch::new("glass-time");
        let path = scratch.0.join("sea.png");
        picture(1600, 1200).save(&path).expect("png");
        let mut worst = 0.0f64;
        for ground in [Ground::Colour([0x3d, 0x3f, 0x3b]), Ground::Picture { path, fit: Fit::Fill, colour: [0; 3] }] {
            let request = Request {
                generation: 1,
                drawn: Drawn { ground, logo: true, logo_size: LogoSize::Large, logo_look: LogoLook::Glass },
                size: (1920, 1080),
                elsewhere: Vec::new(),
                frost: None,
            };
            render(&request);
            let light =
                Request { drawn: Drawn { logo_look: LogoLook::Light, ..request.drawn.clone() }, ..request.clone() };
            let (mut glass, mut plain) = (f64::MAX, f64::MAX);
            for _ in 0..3 {
                let start = Instant::now();
                assert_eq!(render(&request).logo_look, LogoLook::Glass);
                glass = glass.min(start.elapsed().as_secs_f64());
                let start = Instant::now();
                render(&light);
                plain = plain.min(start.elapsed().as_secs_f64());
            }
            eprintln!(
                "glass at 1920 x 1080, Large, over {:?}: {:.1} ms, against {:.1} ms without (best of 3)",
                request.drawn.ground,
                glass * 1000.0,
                plain * 1000.0
            );
            worst = worst.max(glass - plain);
        }
        assert!(cfg!(debug_assertions) || worst < 1.0, "{worst} s");
    }

    #[test]
    fn the_plain_background_follows_the_theme_and_a_chosen_colour_stays() {
        use zyme_settings::theme::{AREA as THEME, RESEARCH_BLUE};
        let scratch = Scratch::new("theme");
        let mut follower = Follower::new(Some(scratch.store()));
        assert_eq!(follower.poll((1920, 1080)).expect("first").drawn.ground, Ground::Colour(GREY.ground));
        assert_eq!(follower.ground(), GREY.ground);

        let choose = |scheme| {
            scratch
                .store()
                .change(|settings| {
                    let mut theme = Theme::read(settings);
                    theme.choose(scheme);
                    settings.set_area(THEME, &theme).expect("serialise");
                })
                .expect("write");
        };
        choose(&RESEARCH_BLUE);
        let blue = follower.poll((1920, 1080)).expect("the theme moved the ground");
        assert_eq!(blue.drawn.ground, Ground::Colour(RESEARCH_BLUE.ground));
        assert_eq!(follower.ground(), RESEARCH_BLUE.ground, "the shell's windows take it");

        // A colour chosen is the person's, whatever the theme.
        scratch.set(|b| {
            b.choose_colour("#3d3f3b");
        });
        assert_eq!(follower.poll((1920, 1080)).expect("a colour").drawn.ground, Ground::Colour([0x3d, 0x3f, 0x3b]));
        choose(&GREY);
        assert_eq!(follower.poll((1920, 1080)), None, "the chosen colour stays");
        assert_eq!(follower.ground(), GREY.ground, "while the windows go back");

        // A colour of one's own as the theme ([221]): the windows take it.
        scratch
            .store()
            .change(|settings| {
                let mut theme = Theme::read(settings);
                assert!(theme.choose_hex("#2e5e3a"));
                settings.set_area(THEME, &theme).expect("serialise");
            })
            .expect("write");
        follower.poll((1920, 1080));
        assert_eq!(follower.ground(), [0x2e, 0x5e, 0x3a]);
    }

    /// The look ([354]): Original with nothing stored, and each way as
    /// Settings writes it, seen on the next poll, as the ground is.
    #[test]
    fn the_look_is_original_until_stored_and_follows_the_store() {
        use zyme_settings::theme::AREA as THEME;
        assert_eq!(Follower::new(None).look(), Look::Original, "no store: the default");
        let scratch = Scratch::new("theme-look");
        let mut follower = Follower::new(Some(scratch.store()));
        follower.poll((1920, 1080));
        assert_eq!(follower.look(), Look::Original, "nothing stored");
        for look in [Look::TightBevel, Look::Original] {
            scratch
                .store()
                .change(|settings| {
                    let mut theme = Theme::read(settings);
                    theme.set_look(look);
                    settings.set_area(THEME, &theme).expect("serialise");
                })
                .expect("write");
            follower.poll((1920, 1080));
            assert_eq!(follower.look(), look);
        }
    }

    #[test]
    fn a_picture_that_cannot_be_read_shows_the_colour() {
        let request = Request {
            generation: 1,
            drawn: Drawn {
                ground: Ground::Picture { path: "/nonexistent/x.png".into(), fit: Fit::Fill, colour: [1, 2, 3] },
                logo: true,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light,
            },
            size: (10, 10),
            elsewhere: Vec::new(),
            frost: None,
        };
        assert_eq!(
            render(&request),
            Shown {
                painted: Painted::Colour([1, 2, 3]),
                logo: true,
                logo_size: LogoSize::Medium,
                logo_look: LogoLook::Light,
                frost: None,
                elsewhere: Vec::new()
            }
        );
        let mut background = Background { kind: Kind::Colour, ..Background::default() };
        background.colour = Some("#010203".into());
        assert_eq!(
            render(&Request { drawn: background.drawn(zyme_settings::background::GROUND), ..request }).painted,
            Painted::Colour([1, 2, 3])
        );
    }

    /// Two displays ([552]): each gets the background at its own size, the
    /// logo never on the other one, and a change in Settings reaches both.
    #[test]
    fn the_other_displays_get_the_background_at_their_own_size() {
        let scratch = Scratch::new("elsewhere");
        let mut follower = Follower::new(Some(scratch.store()));
        let side = |id, width, height| Elsewhere { id, size: (width, height) };
        follower.measure_elsewhere(vec![side(1, 0, 0)]);
        let first = follower.poll((200, 100)).expect("the first poll asks");
        assert_eq!(first.elsewhere, [], "no size yet: nothing to fit");
        let grey = Painted::Colour(GREY.ground);
        assert_eq!(render(&first).on((0, 0)), Some(&grey), "a colour needs none");

        let path = scratch.0.join("dunes.png");
        picture(40, 20).save(&path).expect("png");
        scratch.set(|b| b.choose_picture(&path));
        follower.measure_elsewhere(vec![side(1, 90, 160), side(2, 200, 100), side(3, 90, 160)]);
        let request = follower.poll((200, 100)).expect("the picture");
        assert_eq!(request.elsewhere, [(90, 160), (200, 100)], "each size once");
        let shown = render(&request);
        assert!(shown.logo, "the main display's");
        let sized = |shown: &Shown, size| match shown.on(size) {
            Some(Painted::Picture { pixels, .. }) => Some(pixels.dimensions()),
            _ => None,
        };
        assert_eq!(sized(&shown, (90, 160)), Some((90, 160)), "fitted to a display on its side");
        assert_eq!(shown.elsewhere.len(), 1, "one of the main display's size shares its picture");
        assert_eq!(shown.on((200, 100)), Some(&shown.painted));
        assert_eq!(shown.on((300, 300)), None, "a size not asked for keeps what it has");
        assert_eq!(follower.poll((200, 100)), None, "nothing changed: nothing is drawn again");

        // Glass is baked into the main display's picture and no other's.
        scratch.set(|b| b.logo_look = LogoLook::Glass);
        let glass = render(&follower.poll((200, 100)).expect("Glass"));
        assert_ne!(glass.on((200, 100)), Some(&glass.painted));
        assert_eq!(glass.on((200, 100)), Some(&shown.painted), "the bare picture");
        assert_eq!(sized(&glass, (90, 160)), Some((90, 160)));

        // Over a colour too, and a change of colour is every display's.
        scratch.set(|b| {
            b.choose_colour("#3d3f3b");
        });
        let coloured = render(&follower.poll((200, 100)).expect("a colour"));
        assert!(matches!(coloured.painted, Painted::Picture { .. }), "the logo's glass");
        assert_eq!(coloured.on((90, 160)), Some(&Painted::Colour([0x3d, 0x3f, 0x3b])));
        assert_eq!(coloured.on((200, 100)), Some(&Painted::Colour([0x3d, 0x3f, 0x3b])));
    }

    /// A display that comes, goes or changes asks for the background again,
    /// over a colour too, as its surface is new and shows nothing yet.
    #[test]
    fn a_display_connected_or_disconnected_is_followed() {
        let scratch = Scratch::new("hotplug");
        let mut follower = Follower::new(Some(scratch.store()));
        let side = |id| Elsewhere { id, size: (90, 160) };
        assert!(follower.poll((200, 100)).is_some());
        follower.measure_elsewhere(vec![side(1)]);
        assert!(follower.poll((200, 100)).is_some(), "connected");
        follower.measure_elsewhere(vec![side(1)]);
        assert_eq!(follower.poll((200, 100)), None, "as it was");
        follower.measure_elsewhere(vec![side(2)]);
        assert!(follower.poll((200, 100)).is_some(), "unplugged and back between two polls, the same size");
        follower.measure_elsewhere(vec![Elsewhere { id: 2, size: (160, 90) }]);
        assert_eq!(follower.poll((200, 100)).expect("turned").elsewhere, [(160, 90)]);
        follower.measure_elsewhere(Vec::new());
        assert_eq!(follower.poll((200, 100)).expect("disconnected").elsewhere, []);
    }

    #[test]
    fn each_fit_places_the_picture_at_a_screen_size() {
        let screen = (1920, 1080);
        // A 4:3 picture, 800 by 600.
        assert_eq!(place(Fit::Fill, (800, 600), screen), Placement { x: 0, y: -180, width: 1920, height: 1440 });
        assert_eq!(place(Fit::Fit, (800, 600), screen), Placement { x: 240, y: 0, width: 1440, height: 1080 });
        assert_eq!(place(Fit::Centre, (800, 600), screen), Placement { x: 560, y: 240, width: 800, height: 600 });
        assert_eq!(place(Fit::Tile, (800, 600), screen), Placement { x: 0, y: 0, width: 800, height: 600 });
        // Larger than the screen: Centre crops evenly.
        assert_eq!(
            place(Fit::Centre, (4000, 2000), screen),
            Placement { x: -1040, y: -460, width: 4000, height: 2000 }
        );
    }

    #[test]
    fn composing_covers_or_leaves_clear_by_fit() {
        let picture = picture(40, 20);
        let fill = compose(&picture, Fit::Fill, (100, 100));
        assert_eq!(fill.dimensions(), (100, 100));
        assert!(fill.pixels().all(|p| p[3] == 255), "Fill covers the screen");

        let fit = compose(&picture, Fit::Fit, (100, 100));
        assert_eq!(*fit.get_pixel(50, 10), CLEAR, "above the picture: the colour shows");
        assert_eq!(*fit.get_pixel(50, 50), RED);

        let centre = compose(&picture, Fit::Centre, (100, 100));
        assert_eq!(*centre.get_pixel(30, 40), Rgba([0, 0, 255, 255]), "at its own size, in the middle");
        assert_eq!(*centre.get_pixel(29, 40), CLEAR);
        assert_eq!(*centre.get_pixel(69, 59), RED);
        assert_eq!(*centre.get_pixel(70, 60), CLEAR);

        let tile = compose(&picture, Fit::Tile, (100, 50));
        for (x, y) in [(0, 0), (40, 0), (80, 20), (0, 40)] {
            assert_eq!(*tile.get_pixel(x, y), Rgba([0, 0, 255, 255]), "a tile starts at {x},{y}");
        }
    }
}
