//! The Background page ([147], on every platform): the look first ([354]),
//! Original or Tight bevel, how every Zyme window and the shell are drawn;
//! then the theme ([219]), Grey, Research blue or Custom, a colour of the person's own from
//! `@zyme`'s colour picker ([229]), the ground every Zyme window, the shell
//! and the title bars take; then a plain colour from a swatch or the
//! picker (the theme's ground until one is chosen), or a
//! picture chosen through Zyme's file browser (`zyme_app::pick_file`,
//! which starts in `~/Zyme`) and fitted as Fill, Fit, Centre or Tile; and
//! the Logo switch, Zyme OS's logo centred over either ([217]), Small,
//! Medium or Large ([221]), Light, Dark or Glass ([238]). The recent
//! pictures show as thumbnails to pick again. Last, TRANSPARENCY: the
//! shell's bars ([243]) and every Zyme app's window ([244]), each from
//! solid down to half, over the wallpaper; under the bars' slider a Blur
//! switch ([304]) that frosts the wallpaper behind them, and in the Linux
//! session one under the windows' ([305]) that frosts what shows through
//! them; and OWN TITLE BARS ([317]), Zyme's apps drawing their title bars
//! themselves, which a window takes as it opens.
//!
//! Each change is written to `settings.json`'s `"background"`, `"theme"`,
//! `"transparency"` or `"title_bars"` area at once (`zyme_settings::background`,
//! `zyme_settings::theme`, `zyme_settings::transparency`,
//! `zyme_settings::title_bars`), read
//! afresh so a hand edit isn't lost; `zyme-shell` follows the file and
//! redraws, every app follows the look, the theme and the windows'
//! opacity, and Settings' own window takes them at once. Choosing
//! the theme's own ground as the colour leaves the colour unchosen, so it
//! keeps following the theme. The thumbnails are made off
//! the UI thread by `zyme-thumbs`, the cache Files and the desktop share.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;

use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use zyme_settings::Store;
use zyme_settings::background::{AREA, Background, Fit, Kind, LogoLook, LogoSize, Rgb, hex, parse_hex};
use zyme_settings::theme::{self, CUSTOM, CUSTOM_INDEX, Look, THEMES, Theme};
use zyme_settings::title_bars::{self, TitleBars};
use zyme_settings::transparency::{self, Transparency};

use crate::{App, RecentPicture, Swatch, ThemeChoice};

/// What the picker offers: the rasters the thumbnailer (and so the shell)
/// decodes, and Zyme's own `.zyme`, flattened.
pub const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "webp", "gif", "tif", "tiff", "bmp", "zyme"];

/// Whether the Blur switch shows ([305]): the blur is Wayfire's, so only in
/// the Linux session.
pub const BLUR_HERE: bool = cfg!(target_os = "linux");

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    store: Option<Store>,
    pub background: Background,
    pub theme: Theme,
    pub transparency: Transparency,
    pub title_bars: TitleBars,
    /// A change that couldn't be written; "" for none.
    pub notice: String,
}

impl Page {
    /// The background as stored (the defaults with no store, or one that
    /// can't be read).
    pub fn new(store: Option<Store>) -> Page {
        let settings = store.as_ref().and_then(|store| store.read().ok()).unwrap_or_default();
        Page {
            store,
            background: settings.area(AREA),
            theme: Theme::read(&settings),
            transparency: Transparency::read(&settings),
            title_bars: TitleBars::read(&settings),
            notice: String::new(),
        }
    }

    /// The theme's ground: the colour until one is chosen.
    pub fn ground(&self) -> Rgb {
        self.theme.ground()
    }

    /// Changes the stored background: read afresh, `change` applied, written
    /// back. Without a store only the page changes.
    fn edit(&mut self, change: impl Fn(&mut Background)) -> io::Result<()> {
        if self.store.is_none() {
            change(&mut self.background);
        } else if let Some(background) = self.write(AREA, "background", change)? {
            self.background = background;
        }
        Ok(())
    }

    /// Changes an area of the store, read afresh: `change` applied to it,
    /// written back, and the area as written returned (`None` without a
    /// store).
    fn write<T>(&mut self, area: &str, what: &str, change: impl Fn(&mut T)) -> io::Result<Option<T>>
    where
        T: serde::Serialize + serde::de::DeserializeOwned + Default,
    {
        let Some(store) = &self.store else {
            return Ok(None);
        };
        let mut written = None;
        let result = store.change(|settings| {
            let mut value: T = settings.area(area);
            change(&mut value);
            if settings.set_area(area, &value).is_ok() {
                written = Some(value);
            }
        });
        match result {
            Ok(_) => {
                self.notice.clear();
                Ok(written)
            }
            Err(err) => {
                self.notice = format!("Couldn't save the {what}: {err}");
                Err(err)
            }
        }
    }

    /// One of the themes ([`THEMES`]), by its place in the list, or
    /// Custom ([`CUSTOM_INDEX`]) at its colour as last left.
    pub fn theme(&mut self, index: usize) -> io::Result<()> {
        let choose = |theme: &mut Theme| match THEMES.get(index) {
            Some(scheme) => theme.choose(scheme),
            None => theme.choose_custom(),
        };
        if index > CUSTOM_INDEX {
            return Ok(());
        }
        if self.store.is_none() {
            choose(&mut self.theme);
        } else if let Some(theme) = self.write(theme::AREA, "theme", choose)? {
            self.theme = theme;
        }
        Ok(())
    }

    /// The look ([354]), by its word (`"tight-bevel"`); any other word is
    /// Original. Written beside the theme's colours, where every app, the
    /// shell and the session's `wayfire.ini` follow it.
    pub fn look(&mut self, key: &str) -> io::Result<()> {
        let look = Look::ALL.into_iter().find(|look| look.key() == key).unwrap_or_default();
        let choose = |theme: &mut Theme| theme.set_look(look);
        if self.store.is_none() {
            choose(&mut self.theme);
        } else if let Some(theme) = self.write(theme::AREA, "theme", choose)? {
            self.theme = theme;
        }
        Ok(())
    }

    /// A colour of the person's own as the theme, Custom's from now on, as
    /// the picker gives it; text that isn't a colour changes nothing.
    pub fn theme_hex(&mut self, text: &str) -> io::Result<bool> {
        if parse_hex(text).is_none() {
            return Ok(false);
        }
        if self.store.is_none() {
            self.theme.choose_hex(text);
        } else if let Some(theme) = self.write(theme::AREA, "theme", |theme: &mut Theme| {
            theme.choose_hex(text);
        })? {
            self.theme = theme;
        }
        Ok(true)
    }

    pub fn pick(&mut self, path: &Path) -> io::Result<()> {
        self.edit(|background| background.choose_picture(path))
    }

    /// The logo on or off, over whatever the background is.
    pub fn logo(&mut self, on: bool) -> io::Result<()> {
        self.edit(|background| background.logo = on)
    }

    /// The logo's size, by name ("small", "medium", "large").
    pub fn logo_size(&mut self, name: &str) -> io::Result<()> {
        let Some(size) = LogoSize::named(name) else { return Ok(()) };
        self.edit(|background| background.logo_size = size)
    }

    /// How the logo looks, by name ("light", "dark", "glass").
    pub fn logo_look(&mut self, name: &str) -> io::Result<()> {
        let Some(look) = LogoLook::named(name) else { return Ok(()) };
        self.edit(|background| background.logo_look = look)
    }

    /// The bars' opacity in percent, as the slider gives it: held between
    /// half and solid.
    pub fn bars(&mut self, percent: f32) -> io::Result<()> {
        let set = |transparency: &mut Transparency| transparency.set_bars(percent);
        if self.store.is_none() {
            set(&mut self.transparency);
        } else if let Some(transparency) = self.write(transparency::AREA, "transparency", set)? {
            self.transparency = transparency;
        }
        Ok(())
    }

    /// Whether the shell frosts the wallpaper behind its see-through bars
    /// ([304]): the shell follows the file and makes the blurred strips.
    pub fn bars_blur(&mut self, on: bool) -> io::Result<()> {
        let set = |transparency: &mut Transparency| transparency.set_bars_blur(on);
        if self.store.is_none() {
            set(&mut self.transparency);
        } else if let Some(transparency) = self.write(transparency::AREA, "transparency", set)? {
            self.transparency = transparency;
        }
        Ok(())
    }

    /// Every Zyme window's opacity in percent ([244]), as the slider gives
    /// it: held between half and solid, as the bars' is.
    pub fn windows(&mut self, percent: f32) -> io::Result<()> {
        let set = |transparency: &mut Transparency| transparency.set_windows(percent);
        if self.store.is_none() {
            set(&mut self.transparency);
        } else if let Some(transparency) = self.write(transparency::AREA, "transparency", set)? {
            self.transparency = transparency;
        }
        Ok(())
    }

    /// Whether the compositor blurs what shows through Zyme's windows
    /// ([305]): the session's follower makes `wayfire.ini` again, and
    /// Wayfire loads or unloads its `blur` plugin.
    pub fn blur(&mut self, on: bool) -> io::Result<()> {
        let set = |transparency: &mut Transparency| transparency.set_blur(on);
        if self.store.is_none() {
            set(&mut self.transparency);
        } else if let Some(transparency) = self.write(transparency::AREA, "transparency", set)? {
            self.transparency = transparency;
        }
        Ok(())
    }

    /// Whether Zyme's apps draw their own title bars ([317]): each app's
    /// window takes it as it opens, and the session's follower makes
    /// `wayfire.ini` again, Wayfire's bar off for them.
    pub fn own_title_bars(&mut self, on: bool) -> io::Result<()> {
        let set = |bars: &mut TitleBars| bars.set_own(on);
        if self.store.is_none() {
            set(&mut self.title_bars);
        } else if let Some(bars) = self.write(title_bars::AREA, "title bars", set)? {
            self.title_bars = bars;
        }
        Ok(())
    }

    /// A picture again, by its place among the recent ones.
    pub fn recent(&mut self, index: usize) -> io::Result<()> {
        let Some(path) = self.background.recent.get(index).cloned() else { return Ok(()) };
        self.pick(&path)
    }

    /// The colour picked, from a swatch or the picker; text that isn't a
    /// colour changes nothing.
    pub fn colour(&mut self, text: &str) -> io::Result<bool> {
        let Some(rgb) = parse_hex(text) else { return Ok(false) };
        let ground = self.ground();
        self.edit(|background| {
            if rgb == ground {
                background.follow_theme();
            } else {
                background.choose_colour(text);
            }
        })?;
        Ok(true)
    }

    pub fn fit(&mut self, name: &str) -> io::Result<()> {
        let Some(fit) = Fit::named(name) else { return Ok(()) };
        self.edit(|background| {
            background.fit = fit;
            background.kind = Kind::Picture;
        })
    }

    /// "picture" or "colour": which choice is lit.
    pub fn mode(&self) -> &'static str {
        if self.background.shown_picture().is_some() { "picture" } else { "colour" }
    }
}

fn colour([r, g, b]: Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(r, g, b)
}

/// The swatches as the page draws them, the theme's ground first.
pub fn swatches(ground: Rgb) -> Vec<Swatch> {
    zyme_settings::background::swatches(ground)
        .into_iter()
        .map(|rgb| Swatch { colour: colour(rgb), hex: hex(rgb).into() })
        .collect()
}

/// The themes as the page draws them, Custom last, the current one lit.
pub fn themes(page: &Page) -> Vec<ThemeChoice> {
    let current = page.theme.current();
    let shipped = THEMES.iter().map(|scheme| (scheme.name, scheme.ground, false));
    shipped
        .chain([(CUSTOM, page.theme.custom(), true)])
        .enumerate()
        .map(|(index, (name, ground, custom))| ThemeChoice {
            name: name.into(),
            colour: colour(ground),
            current: current == index,
            custom,
        })
        .collect()
}

/// A recent picture's thumbnail.
#[derive(Clone)]
pub enum Thumb {
    Making,
    Made(Image),
    /// It couldn't be read (gone, say).
    Missing,
}

/// The thumbnails asked for so far, by path.
pub type Thumbs = Rc<RefCell<HashMap<PathBuf, Thumb>>>;

/// A finished thumbnail, from the worker: plain pixels, as `Image` stays on
/// the UI thread.
type Made = (PathBuf, Option<SharedPixelBuffer<Rgba8Pixel>>);

/// The recent pictures as the page draws them.
pub fn recent_rows(page: &Page, thumbs: &Thumbs) -> Vec<RecentPicture> {
    let thumbs = thumbs.borrow();
    page.background
        .recent
        .iter()
        .map(|path| {
            let thumb = thumbs.get(path);
            RecentPicture {
                name: path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default().into(),
                thumb: match thumb {
                    Some(Thumb::Made(image)) => image.clone(),
                    _ => Image::default(),
                },
                missing: matches!(thumb, Some(Thumb::Missing)),
                current: page.background.shown_picture() == Some(path.as_path()),
            }
        })
        .collect()
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page, thumbs: &Thumbs) {
    let ground = page.ground();
    // Settings' own window takes the theme at once, and the look.
    app.global::<crate::Theme>().set_ground(colour(ground));
    let look = page.theme.look();
    zyme_app::look::show(
        app,
        if look.bevel() { zyme_app::look::Look::TightBevel } else { zyme_app::look::Look::Original },
    );
    app.set_look(look.key().into());
    app.set_themes(ModelRc::new(VecModel::from(themes(page))));
    app.set_theme_custom(colour(page.theme.custom()));
    let shown = page.background.hex(ground);
    let swatches = swatches(ground);
    app.set_background_own(swatches.iter().all(|swatch| swatch.hex != shown.as_str()));
    app.set_swatches(ModelRc::new(VecModel::from(swatches)));
    app.set_background_mode(page.mode().into());
    app.set_background_fit(page.background.fit.name().into());
    app.set_background_logo(page.background.logo);
    app.set_background_logo_size(page.background.logo_size.name().into());
    app.set_background_logo_look(page.background.logo_look.name().into());
    app.set_background_hex(shown.into());
    app.set_background_colour(colour(page.background.rgb(ground)));
    app.set_background_picture(
        page.background.picture.as_ref().map(|path| path.display().to_string()).unwrap_or_default().into(),
    );
    app.set_transparency_bars(f32::from(page.transparency.bars()));
    app.set_transparency_bars_blur(page.transparency.bars_blur());
    app.set_transparency_windows(f32::from(page.transparency.windows()));
    app.set_transparency_blur_shown(BLUR_HERE);
    app.set_transparency_blur(page.transparency.blur());
    app.set_title_bars_own(page.title_bars.own(look));
    // And its windows' opacity at once, where a window can be see-through.
    if zyme_app::transparency::SEE_THROUGH {
        app.global::<crate::Theme>().set_windows_opacity(page.transparency.windows_alpha());
    }
    app.set_background_notice(page.notice.as_str().into());
    app.set_recent_pictures(ModelRc::new(VecModel::from(recent_rows(page, thumbs))));
}

/// Makes the recent pictures' thumbnails not asked for yet, on a thread;
/// each comes back through `made` and wakes the page.
fn thumbnail_recent(app: &App, page: &Page, thumbs: &Thumbs, made: &mpsc::Sender<Made>) {
    let wanted: Vec<PathBuf> = {
        let asked = thumbs.borrow();
        page.background.recent.iter().filter(|path| !asked.contains_key(*path)).cloned().collect()
    };
    if wanted.is_empty() {
        return;
    }
    thumbs.borrow_mut().extend(wanted.iter().map(|path| (path.clone(), Thumb::Making)));
    let weak = app.as_weak();
    let made = made.clone();
    std::thread::spawn(move || {
        for path in wanted {
            let pixels = zyme_thumbs::thumbnail(&path, zyme_thumbs::Size::Normal).map(|thumb| {
                let (width, height) = thumb.dimensions();
                SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(thumb.as_raw(), width, height)
            });
            if made.send((path, pixels)).is_err() {
                return;
            }
            let _ = weak.upgrade_in_event_loop(|app| app.invoke_background_thumbs_ready());
        }
    });
}

/// Wires the page's callbacks to `page`.
pub fn attach(app: &App, page: Rc<RefCell<Page>>) {
    let thumbs: Thumbs = Rc::default();
    let (made, finished) = mpsc::channel::<Made>();
    app.on_background_thumbs_ready({
        let weak = app.as_weak();
        let (page, thumbs) = (Rc::clone(&page), Rc::clone(&thumbs));
        move || {
            let Some(app) = weak.upgrade() else { return };
            for (path, pixels) in finished.try_iter() {
                let thumb = pixels.map_or(Thumb::Missing, |pixels| Thumb::Made(Image::from_rgba8(pixels)));
                thumbs.borrow_mut().insert(path, thumb);
            }
            show(&app, &page.borrow(), &thumbs);
        }
    });
    show(app, &page.borrow(), &thumbs);
    thumbnail_recent(app, &page.borrow(), &thumbs, &made);

    // Applies a change from the page, shows it, and thumbnails a new picture.
    let change = {
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let thumbs = Rc::clone(&thumbs);
        move |edit: &dyn Fn(&mut Page) -> io::Result<()>| {
            let Some(app) = weak.upgrade() else { return };
            let changed = edit(&mut page.borrow_mut());
            if let Err(err) = changed {
                eprintln!("zyme-settings: background: {err}");
            }
            show(&app, &page.borrow(), &thumbs);
            thumbnail_recent(&app, &page.borrow(), &thumbs, &made);
        }
    };
    let change = Rc::new(change);

    app.on_theme_chosen({
        let change = Rc::clone(&change);
        move |index| change(&|page| page.theme(usize::try_from(index).unwrap_or(usize::MAX)))
    });
    app.on_look_chosen({
        let change = Rc::clone(&change);
        move |key| change(&|page| page.look(&key))
    });
    app.on_theme_colour_chosen({
        let change = Rc::clone(&change);
        move |text| change(&|page| page.theme_hex(&text).map(drop))
    });
    app.on_background_logo_size_chosen({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.logo_size(&name))
    });
    app.on_background_logo_look_chosen({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.logo_look(&name))
    });
    app.on_background_logo_set({
        let change = Rc::clone(&change);
        move |on| change(&|page| page.logo(on))
    });
    app.on_transparency_bars_chosen({
        let change = Rc::clone(&change);
        move |percent| change(&|page| page.bars(percent))
    });
    app.on_transparency_bars_blur_set({
        let change = Rc::clone(&change);
        move |on| change(&|page| page.bars_blur(on))
    });
    app.on_transparency_windows_chosen({
        let change = Rc::clone(&change);
        move |percent| change(&|page| page.windows(percent))
    });
    app.on_transparency_blur_set({
        let change = Rc::clone(&change);
        move |on| change(&|page| page.blur(on))
    });
    app.on_title_bars_own_set({
        let change = Rc::clone(&change);
        move |on| change(&|page| page.own_title_bars(on))
    });
    app.on_background_recent({
        let change = Rc::clone(&change);
        move |index| change(&|page| page.recent(usize::try_from(index).unwrap_or(usize::MAX)))
    });
    app.on_background_fit_chosen({
        let change = Rc::clone(&change);
        move |name| change(&|page| page.fit(&name))
    });
    app.on_background_colour_chosen({
        let change = Rc::clone(&change);
        move |text| change(&|page| page.colour(&text).map(drop))
    });
    app.on_background_choose({
        let change = Rc::clone(&change);
        move || {
            let change = Rc::clone(&change);
            let picking = slint::spawn_local(async move {
                if let Some(path) = zyme_app::pick_file("Choose a background", "Pictures", &PICTURES).await {
                    change(&|page| page.pick(&path));
                }
            });
            if let Err(err) = picking {
                eprintln!("zyme-settings: can't open the picker: {err}");
            }
        }
    });
}
