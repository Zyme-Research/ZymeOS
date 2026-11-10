//! The Background page ([147], on every platform): a plain colour from the
//! hex field or a swatch (the theme's ground until one is chosen), or a
//! picture chosen through Zyme's file browser (`zyme_app::pick_file`,
//! which starts in `~/Zyme`) and fitted as Fill, Fit, Centre or Tile; and
//! the Logo switch, Zyme OS's logo centred over either ([217]). The recent
//! pictures show as thumbnails to pick again.
//!
//! Each change is written to `settings.json`'s `"background"` area at once
//! (`zyme_settings::background`), read afresh so a hand edit isn't lost;
//! `zyme-shell` follows the file and redraws. The thumbnails are made off
//! the UI thread by `zyme-thumbs`, the cache Files and the desktop share.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;

use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use zyme_settings::Store;
use zyme_settings::background::{AREA, Background, Fit, Kind, SWATCHES, hex};

use crate::{App, RecentPicture, Swatch};

/// What the picker offers: the rasters the thumbnailer (and so the shell)
/// decodes, and Zyme's own `.zyme`, flattened.
pub const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "webp", "gif", "tif", "tiff", "bmp", "zyme"];

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    store: Option<Store>,
    pub background: Background,
    /// A change that couldn't be written; "" for none.
    pub notice: String,
}

impl Page {
    /// The background as stored (the defaults with no store, or one that
    /// can't be read).
    pub fn new(store: Option<Store>) -> Page {
        let background = store.as_ref().and_then(|store| store.read().ok()).map(|s| s.area(AREA)).unwrap_or_default();
        Page { store, background, notice: String::new() }
    }

    /// Changes the stored background: read afresh, `change` applied, written
    /// back. Without a store only the page changes.
    fn edit(&mut self, change: impl Fn(&mut Background)) -> io::Result<()> {
        let Some(store) = &self.store else {
            change(&mut self.background);
            return Ok(());
        };
        let mut written = None;
        let result = store.change(|settings| {
            let mut background: Background = settings.area(AREA);
            change(&mut background);
            if settings.set_area(AREA, &background).is_ok() {
                written = Some(background);
            }
        });
        match result {
            Ok(_) => {
                if let Some(background) = written {
                    self.background = background;
                }
                self.notice.clear();
                Ok(())
            }
            Err(err) => {
                self.notice = format!("Couldn't save the background: {err}");
                Err(err)
            }
        }
    }

    pub fn pick(&mut self, path: &Path) -> io::Result<()> {
        self.edit(|background| background.choose_picture(path))
    }

    /// The logo on or off, over whatever the background is.
    pub fn logo(&mut self, on: bool) -> io::Result<()> {
        self.edit(|background| background.logo = on)
    }

    /// A picture again, by its place among the recent ones.
    pub fn recent(&mut self, index: usize) -> io::Result<()> {
        let Some(path) = self.background.recent.get(index).cloned() else { return Ok(()) };
        self.pick(&path)
    }

    /// The colour typed or picked; text that isn't a colour changes nothing.
    pub fn colour(&mut self, text: &str) -> io::Result<bool> {
        if zyme_settings::background::parse_hex(text).is_none() {
            return Ok(false);
        }
        self.edit(|background| {
            background.choose_colour(text);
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

/// The swatches as the page draws them.
pub fn swatches() -> Vec<Swatch> {
    SWATCHES
        .iter()
        .map(|&[r, g, b]| Swatch { colour: slint::Color::from_rgb_u8(r, g, b), hex: hex([r, g, b]).into() })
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
    let [r, g, b] = page.background.rgb();
    app.set_background_mode(page.mode().into());
    app.set_background_fit(page.background.fit.name().into());
    app.set_background_logo(page.background.logo);
    app.set_background_hex(page.background.hex().into());
    app.set_background_colour(slint::Color::from_rgb_u8(r, g, b));
    app.set_background_picture(
        page.background.picture.as_ref().map(|path| path.display().to_string()).unwrap_or_default().into(),
    );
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
    app.set_swatches(ModelRc::new(VecModel::from(swatches())));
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

    app.on_background_logo_set({
        let change = Rc::clone(&change);
        move |on| change(&|page| page.logo(on))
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
