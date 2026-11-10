//! The wallpaper, as Settings ▸ Background sets it ([147]): a plain colour
//! (the theme's ground until one is chosen) or a picture of the person's
//! fitted to the screen, with Zyme OS's logo centred over it unless it's
//! switched off ([217]), read from `settings.json`'s `"background"` area
//! (`zyme_settings::background`). The theme's ground ([219], the
//! `"theme"` area) is followed from the same file: the shell's windows take
//! it, and so does the plain colour until one is chosen.
//!
//! [`Follower`] follows the file the way `zyme-session` does (a `stat` on
//! each poll, re-read when its mtime, size or inode moves) and says when
//! what's drawn has changed: the background itself, the logo, or, for a
//! picture, the screen's size. A picture is decoded and fitted at the
//! screen's size in physical pixels off the UI thread ([`render`]); the UI
//! then draws it 1:1 over the colour, which shows wherever the picture
//! doesn't reach, and the logo (embedded in the shell) over both.

use std::path::Path;

use image::imageops::{self, FilterType};
use zyme_settings::background::{AREA, Background, Drawn, Fit, Ground, LogoSize, Rgb};
use zyme_settings::theme::{GREY, Theme};
use zyme_settings::{Follow, Store};
use zyme_thumbs::RgbaImage;

/// What to draw, at which size; `generation` orders requests, so a slow
/// decode finishing after a newer choice is dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub generation: u64,
    pub drawn: Drawn,
    /// The screen in physical pixels.
    pub size: (u32, u32),
}

/// The settings, followed, and what was last asked to be drawn.
#[derive(Debug)]
pub struct Follower {
    follow: Option<Follow>,
    last: Option<(Drawn, (u32, u32))>,
    generation: u64,
}

impl Follower {
    /// Follows `store`; with none (no config folder) it's the defaults.
    pub fn new(store: Option<Store>) -> Follower {
        Follower { follow: store.map(Follow::new), last: None, generation: 0 }
    }

    /// The background as stored now.
    fn background(&self) -> Background {
        self.follow.as_ref().map(|follow| follow.settings().area::<Background>(AREA)).unwrap_or_default()
    }

    /// The theme's ground as stored now: Grey's with none.
    pub fn ground(&self) -> Rgb {
        self.follow.as_ref().map_or(GREY.ground, |follow| Theme::read(follow.settings()).ground())
    }

    /// Called on a short tick with the screen's size: a request when what's
    /// drawn should change (the first poll always asks). A picture waits
    /// for a screen with a size; the rest don't depend on it.
    pub fn poll(&mut self, size: (u32, u32)) -> Option<Request> {
        if let Some(follow) = &mut self.follow {
            follow.refresh();
        }
        let drawn = self.background().drawn(self.ground());
        let sized = matches!(drawn.ground, Ground::Picture { .. });
        if sized && (size.0 == 0 || size.1 == 0) {
            return None;
        }
        let key = (drawn, if sized { size } else { (0, 0) });
        if self.last.as_ref() == Some(&key) {
            return None;
        }
        self.generation += 1;
        let request = Request { generation: self.generation, drawn: key.0.clone(), size };
        self.last = Some(key);
        Some(request)
    }
}

/// What the UI shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub painted: Painted,
    /// The logo, centred over what's painted, and its size ([221]).
    pub logo: bool,
    pub logo_size: LogoSize,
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

/// Decodes and fits a request's picture (heavy: run it off the UI
/// thread). A picture that can't be read leaves the colour alone.
pub fn render(request: &Request) -> Shown {
    let painted = match &request.drawn.ground {
        Ground::Colour(rgb) => Painted::Colour(*rgb),
        Ground::Picture { path, fit, colour } => match decode(path) {
            Some(picture) => Painted::Picture { pixels: compose(&picture, *fit, request.size), colour: *colour },
            None => {
                eprintln!("zyme-shell: can't read the background {}: showing its colour", path.display());
                Painted::Colour(*colour)
            }
        },
    };
    Shown { painted, logo: request.drawn.logo, logo_size: request.drawn.logo_size }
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
                logo_size: LogoSize::Medium
            },
            "nothing saved: the ground with the logo"
        );
        assert_eq!(
            render(&first),
            Shown { painted: Painted::Colour([0x1a, 0x1a, 0x1a]), logo: true, logo_size: LogoSize::Medium }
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
            Shown { painted: Painted::Colour([0x3d, 0x3f, 0x3b]), logo: false, logo_size: LogoSize::Medium }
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
                logo_size: LogoSize::Medium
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

    #[test]
    fn a_picture_that_cannot_be_read_shows_the_colour() {
        let request = Request {
            generation: 1,
            drawn: Drawn {
                ground: Ground::Picture { path: "/nonexistent/x.png".into(), fit: Fit::Fill, colour: [1, 2, 3] },
                logo: true,
                logo_size: LogoSize::Medium,
            },
            size: (10, 10),
        };
        assert_eq!(
            render(&request),
            Shown { painted: Painted::Colour([1, 2, 3]), logo: true, logo_size: LogoSize::Medium }
        );
        let mut background = Background { kind: Kind::Colour, ..Background::default() };
        background.colour = Some("#010203".into());
        assert_eq!(
            render(&Request { drawn: background.drawn(zyme_settings::background::GROUND), ..request }).painted,
            Painted::Colour([1, 2, 3])
        );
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
