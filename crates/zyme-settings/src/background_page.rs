//! The Background & Themes page ([147], [242], on every platform), three
//! groups on one scrolling page ([488]):
//!
//! **THEME**: one gallery of every theme, each a thumbnail, the built-in
//! looks first ([354], Original and Tight bevel, drawn small in the current
//! colour) and then the custom themes ([479], [482], the person's own and
//! the system's together) by name, each its sheet cut down to a mini
//! desktop (`zyme_app::custom_theme::thumbnail`, made on the UI thread
//! once for each sheet, ground and Tint, kept in memory, never stored),
//! drawn tinted while its Tint is on ([489]); last, a **New theme** card,
//! which opens Z on the template. No theme ships ([489]), so a fresh
//! install shows Original, Tight bevel and New theme. Clicking one chooses
//! it, how every Zyme window and the shell are drawn. Under it **Edit**,
//! **Duplicate**, **Delete** (after a confirm, to the Trash) and **Show in
//! Files**, the first three for the chosen custom theme only. Then the
//! colour row ([219], [229]): Grey, Research blue or Custom, a colour of
//! the person's own from `@zyme`'s colour picker, the ground every Zyme
//! window, the shell and the title bars take; it reads COLOUR under a
//! built-in look, and TINT under a custom theme, where an on/off switch
//! (off by default) re-tints the theme by the colour from the ground
//! recorded when it was switched on, a muted line under it saying what
//! it does.
//!
//! **BACKGROUND**: a plain colour from a swatch or the picker (the theme's
//! ground until one is chosen), or a picture chosen through Zyme's file
//! browser (`zyme_app::pick_file`, which starts in `~/Zyme`) and fitted as
//! Fill, Fit, Centre or Tile; the Logo switch, Zyme OS's logo centred over
//! either ([217]), Small, Medium or Large ([221]), Light, Dark or Glass
//! ([238]). The recent pictures show as thumbnails to pick again.
//!
//! **TRANSPARENCY**: the shell's bars ([243]) and every Zyme app's window
//! ([244]), each from solid down to half, over the wallpaper; under the
//! bars' slider a Blur switch ([304]) that frosts the wallpaper behind
//! them, and in the Linux session one under the windows' ([305]) that
//! frosts what shows through them; and OWN TITLE BARS ([317]), Zyme's apps
//! drawing their title bars themselves, which a window takes as it opens.
//!
//! Each change is written to `settings.json`'s `"background"`, `"theme"`,
//! `"transparency"` or `"title_bars"` area at once (`zyme_settings::background`,
//! `zyme_settings::theme`, `zyme_settings::transparency`,
//! `zyme_settings::title_bars`), read
//! afresh so a hand edit isn't lost; `zyme-shell` follows the file and
//! redraws, every app follows the look, the theme and the windows'
//! opacity, and Settings' own window takes them at once. Choosing
//! the theme's own ground as the colour leaves the colour unchosen, so it
//! keeps following the theme. The recent pictures' thumbnails are made off
//! the UI thread by `zyme-thumbs`, the cache Files and the desktop share.
//!
//! A custom theme is one PNG sheet, `~/Themes/<name>.png` ([488],
//! `zyme_app::custom_theme`), made in Z beside its `~/Themes/<name>.zyme`:
//! **New** opens Z on a fresh copy of the template,
//! `~/Themes/theme-<stamp>.zyme` (Paper under the guides, a layer Z never
//! exports), and Z's Export as PNG offers the same folder. **Edit** opens
//! the theme's own `.zyme` there, or, where there's none, makes it: the
//! theme's PNG over the template's guides. The page looks once a second,
//! so a sheet exported there shows in the gallery at once. Sharing a theme
//! is sharing the PNG.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;

use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel};
use zyme_settings::Store;
use zyme_settings::background::{AREA, Background, Fit, Kind, LogoLook, LogoSize, Rgb, hex, parse_hex};
use zyme_settings::theme::{self, CUSTOM, CUSTOM_INDEX, Look, THEMES, Theme};
use zyme_settings::title_bars::{self, TitleBars};
use zyme_settings::transparency::{self, Transparency};

use crate::{App, RecentPicture, Swatch, ThemeCard, ThemeChoice};

/// What the picker offers: the rasters the thumbnailer (and so the shell)
/// decodes, and Zyme's own `.zyme`, flattened.
pub const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "webp", "gif", "tif", "tiff", "bmp", "zyme"];

/// Whether the Blur switch shows ([305]): the blur is Wayfire's, so only in
/// the Linux session.
pub const BLUR_HERE: bool = cfg!(target_os = "linux");

/// How often the page looks at the file and the installed themes for a
/// change made elsewhere: a sheet Z has just exported to the themes folder.
pub const POLL: std::time::Duration = std::time::Duration::from_secs(1);

/// Opens Z on `piece`: the one beside this program if there is one (a
/// `cargo run`), else the installed one. It runs on its own; a thread
/// waits for it so it leaves nothing behind.
fn launch_z(piece: &Path) -> io::Result<()> {
    let beside =
        std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("zyme-z"))).filter(|path| path.is_file());
    let program = beside.unwrap_or_else(|| PathBuf::from("zyme-z"));
    let mut child = std::process::Command::new(program).arg(piece).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// `zyme-files` on `folder`: the one beside this program if there is one,
/// else the installed one, waited for on a thread, as [`launch_z`] does Z.
fn open_in_files(folder: &Path) -> io::Result<()> {
    let name = format!("zyme-files{}", std::env::consts::EXE_SUFFIX);
    let beside =
        std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(&name))).filter(|path| path.is_file());
    let program = beside.unwrap_or_else(|| PathBuf::from(name));
    let mut child = std::process::Command::new(program).arg(folder).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Moves `paths` to the platform's trash, as Files' Delete does.
fn trash(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|err| format!("couldn't move to the Trash: {err}"))
}

/// Every custom theme's name and its sheet's modified time: what the poll
/// compares, so a sheet exported again over itself is seen too.
fn sheets_seen() -> Vec<(String, Option<std::time::SystemTime>)> {
    zyme_app::custom_theme::installed()
        .into_iter()
        .map(|name| {
            let modified = zyme_app::custom_theme::find(&name)
                .and_then(|file| std::fs::metadata(file).and_then(|meta| meta.modified()).ok());
            (name, modified)
        })
        .collect()
}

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

    /// The theme area read afresh from the store: true if it changed
    /// since the page last read or wrote it (another program, or a hand,
    /// wrote it).
    pub fn reread_theme(&mut self) -> bool {
        let Some(settings) = self.store.as_ref().and_then(|store| store.read().ok()) else { return false };
        let theme = Theme::read(&settings);
        let changed = theme != self.theme;
        self.theme = theme;
        changed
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

    /// Changes the stored theme area, read afresh, as [`Page::edit`] does
    /// the background's.
    fn edit_theme(&mut self, change: impl Fn(&mut Theme)) -> io::Result<()> {
        if self.store.is_none() {
            change(&mut self.theme);
        } else if let Some(theme) = self.write(theme::AREA, "theme", change)? {
            self.theme = theme;
        }
        Ok(())
    }

    /// The theme chosen in the gallery ([488]), by its card's id: a
    /// built-in look's word (`"original"`, `"tight-bevel"`), else a custom
    /// theme's name, which chooses it and the custom look. Written beside
    /// the colours, where every app, the shell and the session's
    /// `wayfire.ini` follow it. A name with no theme installed changes
    /// nothing.
    pub fn choose_theme(&mut self, id: &str) -> io::Result<()> {
        if let Some(look) = [Look::Original, Look::TightBevel].into_iter().find(|look| look.key() == id) {
            return self.edit_theme(|theme| theme.set_look(look));
        }
        if !zyme_app::custom_theme::installed().iter().any(|installed| installed == id) {
            return Ok(());
        }
        self.edit_theme(|theme| {
            theme.set_custom_theme(id);
            theme.set_look(Look::Custom);
        })
    }

    /// The custom theme's Tint ([488]): on records the ground in use, and
    /// the theme is re-tinted from it; off shows it as made.
    pub fn tint(&mut self, on: bool) -> io::Result<()> {
        self.edit_theme(|theme| theme.set_tint(on))
    }

    /// The custom theme chosen now, if the look is one.
    pub fn chosen_custom(&self) -> Option<String> {
        self.theme.custom_theme().filter(|_| self.theme.look() == Look::Custom).map(str::to_owned)
    }

    /// **New**: opens Z on a fresh custom theme sheet in `themes`
    /// (`~/Themes`), made from the template ([482]); the notice says why not.
    pub fn new_theme(&mut self, themes: &Path, open: impl Fn(&Path) -> io::Result<()>) {
        let made = crate::sheet::new_sheet(themes, &zyme_io::stamp_now());
        self.notice = match made.and_then(|piece| open(&piece).map_err(|err| format!("can't open Z: {err}"))) {
            Ok(()) => String::new(),
            Err(why) => format!("Couldn't make a theme sheet: {why}"),
        };
    }

    /// **Edit**: opens Z on the theme `name`'s sheet ([482]):
    /// `<themes>/<name>.zyme` if it's there, else made there from its PNG
    /// over the template's guides; the notice says why not.
    pub fn edit_theme_sheet(&mut self, name: &str, themes: &Path, open: impl Fn(&Path) -> io::Result<()>) {
        let Some(png) = zyme_app::custom_theme::find(name) else {
            self.notice = format!("No theme called {name} is installed.");
            return;
        };
        let sheet = crate::sheet::sheet_for(themes, name, &png);
        self.notice = match sheet.and_then(|piece| open(&piece).map_err(|err| format!("can't open Z: {err}"))) {
            Ok(()) => String::new(),
            Err(why) => format!("Couldn't open {name} in Z: {why}"),
        };
    }

    /// **Duplicate**: the theme `name` copied into `themes` as
    /// "<name> copy" ([`crate::sheet::duplicate`]), and the copy chosen, so
    /// Edit goes on to it; the notice says why not.
    pub fn duplicate_theme(&mut self, name: &str, themes: &Path) -> io::Result<()> {
        let Some(png) = zyme_app::custom_theme::find(name) else {
            self.notice = format!("No theme called {name} is installed.");
            return Ok(());
        };
        match crate::sheet::duplicate(themes, name, &png) {
            Ok(copy) => {
                self.notice.clear();
                self.edit_theme(|theme| {
                    theme.set_custom_theme(&copy);
                    theme.set_look(Look::Custom);
                })
            }
            Err(why) => {
                self.notice = format!("Couldn't duplicate {name}: {why}");
                Ok(())
            }
        }
    }

    /// **Delete**, once confirmed: the theme `name`'s PNG and its `.zyme`
    /// in `themes` moved to the Trash by `trash`, and the theme forgotten
    /// (Original in its place if it was the one, [490]). Only the
    /// person's own themes, in `themes`, can go; the notice says why not.
    pub fn delete_theme(
        &mut self,
        name: &str,
        themes: &Path,
        trash: impl Fn(&[PathBuf]) -> Result<(), String>,
    ) -> io::Result<()> {
        let png = themes.join(format!("{name}.png"));
        if zyme_app::custom_theme::find_in(&[themes.to_owned()], name).is_none() {
            self.notice = format!("{name} isn't one of yours, so it can't be deleted.");
            return Ok(());
        }
        let piece = themes.join(format!("{name}.zyme"));
        let gone: Vec<PathBuf> = [png, piece].into_iter().filter(|path| path.exists()).collect();
        if let Err(why) = trash(&gone) {
            self.notice = format!("Couldn't delete {name}: {why}");
            return Ok(());
        }
        self.notice.clear();
        self.edit_theme(|theme| theme.forget_custom_theme(name))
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
        .chain([(CUSTOM, page.theme.own_colour(), true)])
        .enumerate()
        .map(|(index, (name, ground, custom))| ThemeChoice {
            name: name.into(),
            colour: colour(ground),
            current: current == index,
            custom,
        })
        .collect()
}

/// A custom theme's thumbnail as last made, by its sheet: the sheet's
/// modified time, the ground it was made over, the ground its Tint was
/// switched on with (none: as made), and the picture.
type SheetThumb = (Option<std::time::SystemTime>, Rgb, Option<Rgb>, Image);

thread_local! {
    /// The custom themes' thumbnails ([488]), by sheet, kept for the
    /// process: remade only when the sheet, the ground or the Tint changes.
    static SHEET_THUMBS: RefCell<HashMap<PathBuf, SheetThumb>> = RefCell::new(HashMap::new());
}

/// The thumbnail of the sheet at `file` over `ground`, tinted from
/// `made_with` while its Tint is on ([489]): from the cache, else made from
/// the sheet ([`zyme_app::custom_theme::thumbnail`]) and kept. A sheet that
/// won't read is an empty picture.
fn sheet_thumbnail(file: &Path, ground: Rgb, made_with: Option<Rgb>) -> Image {
    let modified = std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
    SHEET_THUMBS.with_borrow_mut(|cache| {
        if let Some((seen, under, tint, image)) = cache.get(file)
            && *seen == modified
            && *under == ground
            && *tint == made_with
        {
            return image.clone();
        }
        let image = image::open(file).map_or_else(
            |_| Image::default(),
            |sheet| {
                let sheet = zyme_app::custom_theme::to_sheet(sheet.into_rgba8());
                let thumb = zyme_app::custom_theme::thumbnail(&sheet, ground, made_with);
                let (width, height) = thumb.dimensions();
                Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(thumb.as_raw(), width, height))
            },
        );
        cache.insert(file.to_owned(), (modified, ground, made_with, image.clone()));
        image
    })
}

/// The gallery's cards ([488]): Original and Tight bevel, then every custom
/// theme installed by name, the chosen one marked, each drawn tinted while
/// its Tint is on, and last the New theme card ([489]), whose id is empty.
pub fn theme_cards(page: &Page) -> Vec<ThemeCard> {
    let look = page.theme.look();
    let ground = page.ground();
    let builtin = [Look::Original, Look::TightBevel].map(|each| ThemeCard {
        id: each.key().into(),
        name: each.name().into(),
        picture: Image::default(),
        builtin: true,
        chosen: look == each,
        own: false,
        new: false,
    });
    let chosen = page.chosen_custom();
    let custom = zyme_app::custom_theme::installed().into_iter().map(|name| ThemeCard {
        picture: zyme_app::custom_theme::find(&name)
            .map(|file| sheet_thumbnail(&file, ground, page.theme.made_with(&name)))
            .unwrap_or_default(),
        builtin: false,
        chosen: chosen.as_deref() == Some(name.as_str()),
        own: zyme_app::custom_theme::is_users(&name),
        new: false,
        id: name.as_str().into(),
        name: name.into(),
    });
    let new = ThemeCard {
        id: "".into(),
        name: "New theme".into(),
        picture: Image::default(),
        builtin: false,
        chosen: false,
        own: false,
        new: true,
    };
    builtin.into_iter().chain(custom).chain([new]).collect()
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
    zyme_app::look::show(app, zyme_app::look::Look::from_key(Some(look.key())));
    // And the custom theme's pictures ([479]), as made, or with its Tint
    // on re-tinted for the ground from the one recorded then ([488]).
    let pictures = page.theme.custom_theme().filter(|_| look == Look::Custom).map(|name| {
        let made_with = page.theme.made_with(name).unwrap_or(ground);
        zyme_app::custom_theme::pictures(name, colour(made_with), colour(ground))
    });
    zyme_app::custom_theme::show(app, pictures.as_deref());
    app.set_look(look.key().into());
    let chosen = page.chosen_custom();
    app.set_theme_custom_chosen(chosen.as_deref().unwrap_or_default().into());
    app.set_theme_own(chosen.as_deref().is_some_and(zyme_app::custom_theme::is_users));
    app.set_theme_tint(chosen.as_deref().is_some_and(|name| page.theme.tinted(name)));
    app.set_theme_cards(ModelRc::new(VecModel::from(theme_cards(page))));
    app.set_themes(ModelRc::new(VecModel::from(themes(page))));
    app.set_theme_custom(colour(page.theme.own_colour()));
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
    app.on_theme_picked({
        let change = Rc::clone(&change);
        move |id| change(&|page| page.choose_theme(&id))
    });
    app.on_theme_tint_set({
        let change = Rc::clone(&change);
        move |on| change(&|page| page.tint(on))
    });
    // A theme made in Z ([482]): a sheet exported to the themes folder (or
    // exported again over itself), or a theme chosen in the file by hand;
    // `poll` picks them up, so the page follows without being told.
    let poll = Rc::new(Timer::default());
    poll.start(TimerMode::Repeated, POLL, {
        let weak = app.as_weak();
        let (page, thumbs) = (Rc::clone(&page), Rc::clone(&thumbs));
        let mut seen = sheets_seen();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let now = sheets_seen();
            let reread = page.borrow_mut().reread_theme();
            if reread || now != seen {
                seen = now;
                show(&app, &page.borrow(), &thumbs);
            }
        }
    });
    // Where the sheets go: `~/Themes` ([488]), made on first use.
    let themes = zyme_app::custom_theme::user_folder();
    let no_home = "there's no home folder.";
    // Runs `act` on the page with the themes folder and, if `named`, the
    // chosen custom theme's name; the notice says why not.
    let with_themes = {
        let change = Rc::clone(&change);
        let poll = Rc::clone(&poll);
        move |named: bool, act: &dyn Fn(&mut Page, &Path, &str) -> io::Result<()>| {
            // The poll lives as long as these callbacks, the window's.
            let _ = &poll;
            change(&|page| {
                let name = page.chosen_custom();
                match (&themes, name) {
                    (None, _) => page.notice = format!("Couldn't reach the themes folder: {no_home}"),
                    (Some(_), None) if named => page.notice = "Choose a custom theme first.".to_owned(),
                    (Some(themes), name) => act(page, themes, name.as_deref().unwrap_or_default())?,
                }
                Ok(())
            });
        }
    };
    let with_themes = Rc::new(with_themes);
    app.on_theme_new({
        let with_themes = Rc::clone(&with_themes);
        move || {
            with_themes(false, &|page, themes, _| {
                page.new_theme(themes, launch_z);
                Ok(())
            });
        }
    });
    app.on_theme_edit({
        let with_themes = Rc::clone(&with_themes);
        move || {
            with_themes(true, &|page, themes, name| {
                page.edit_theme_sheet(name, themes, launch_z);
                Ok(())
            });
        }
    });
    app.on_theme_duplicate({
        let with_themes = Rc::clone(&with_themes);
        move || with_themes(true, &|page, themes, name| page.duplicate_theme(name, themes))
    });
    app.on_theme_delete({
        let with_themes = Rc::clone(&with_themes);
        move || with_themes(true, &|page, themes, name| page.delete_theme(name, themes, trash))
    });
    app.on_theme_show_folder({
        let with_themes = Rc::clone(&with_themes);
        move || {
            with_themes(false, &|page, themes, _| {
                page.notice = match std::fs::create_dir_all(themes).and_then(|()| open_in_files(themes)) {
                    Ok(()) => String::new(),
                    Err(err) => format!("Couldn't open the themes folder: {err}"),
                };
                Ok(())
            });
        }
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
