//! Look: one picture, in a window or fullscreen on F, and the rest of its
//! folder a key away
//! (`apps/look.md`).
//!
//! `zyme-look PICTURE` shows the picture in a window, stepping through the
//! pictures of its folder in Files' order by name. `zyme-look --order
//! PICTURE` is how Files opens it (`zyme_filing::look`): in a window too,
//! stepping through the pictures Files' listing shows, in its order, read
//! from standard input. `--fullscreen` starts it fullscreen; nothing in
//! Zyme passes it since [126], so a glance at a picture is one Esc to close. With no picture it asks for one in Files' picker.
//! It shows what Files' large view shows (PNG, JPEG, WebP, a `.zyme` piece
//! flattened), decoded by `zyme-thumbs` as Files' grid decodes them.
//!
//! F toggles fullscreen both ways; Esc closes a window, and in fullscreen
//! leaves it first. Left and Right step;
//! the wheel zooms toward the cursor, + and − about the middle, 0 fits and
//! 1 is 100%; a drag pans. The camera keeps the canvas apps' feel
//! ([`camera`]).
//!
//! Pictures are read on threads of their own, the one showing first and
//! then its neighbours either side, so a step is usually instant; only
//! those three are kept.

mod camera;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::ExitCode;
use std::rc::Rc;

use camera::Camera;
use futures_core::Stream;
use slint::platform::Key;
use slint::{ComponentHandle, Image, SharedPixelBuffer};
use zyme_filing::listing::{self, Column};
use zyme_filing::look;
use zyme_thumbs::RgbaImage;

slint::include_modules!();

const USAGE: &str = "usage: zyme-look [--fullscreen] [PICTURE]\n       zyme-look [--fullscreen] --order PICTURE   (the pictures to step through on stdin, each ended by a NUL)";

/// What the picker offers when Look is opened with no picture.
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// A picture read on its thread: its pixels, or `None` when it can't be.
type Done = (PathBuf, Option<RgbaImage>);

/// A picture as read: ready to draw with its size, or not readable.
enum Read {
    Shown(Image, u32, u32),
    Failed,
}

/// Everything Look knows, with no window.
struct Look {
    /// The pictures to step through, in order, and the one showing.
    order: Vec<PathBuf>,
    at: usize,
    /// The one showing and its neighbours, once read.
    read: HashMap<PathBuf, Read>,
    /// Being read on their threads.
    reading: HashSet<PathBuf>,
    camera: Camera,
    /// Where the pointer and the picture's corner were at a press, while
    /// it's held.
    press: Option<((f32, f32), (f32, f32))>,
    /// Where pictures read on their threads go. Without it (in tests)
    /// they're read in place.
    send: Option<futures_channel::mpsc::UnboundedSender<Done>>,
}

/// What a key leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// Look changed: show it.
    Show,
    Fullscreen(bool),
    Close,
    Nothing,
}

impl Look {
    fn new(send: Option<futures_channel::mpsc::UnboundedSender<Done>>) -> Self {
        Look {
            order: Vec::new(),
            at: 0,
            read: HashMap::new(),
            reading: HashSet::new(),
            camera: Camera::default(),
            press: None,
            send,
        }
    }

    /// Shows `picture`, stepping through `order` (which holds it; if it
    /// doesn't, the picture alone).
    fn open(&mut self, picture: PathBuf, mut order: Vec<PathBuf>) {
        self.at = match order.iter().position(|path| *path == picture) {
            Some(at) => at,
            None => {
                order = vec![picture];
                0
            }
        };
        self.order = order;
        self.read.clear();
        self.load();
    }

    fn current(&self) -> Option<&Path> {
        self.order.get(self.at).map(PathBuf::as_path)
    }

    /// The pictures worth having read: the one showing, then the next, then
    /// the one before.
    fn wanted(&self) -> Vec<PathBuf> {
        let next = self.order.get(self.at + 1);
        let before = self.at.checked_sub(1).and_then(|at| self.order.get(at));
        self.order.get(self.at).into_iter().chain(next).chain(before).cloned().collect()
    }

    /// Forgets what's no longer wanted and reads what's wanted and not yet
    /// read, the one showing first. The camera fits the one showing if it's
    /// read already.
    fn load(&mut self) {
        let wanted = self.wanted();
        self.read.retain(|path, _| wanted.contains(path));
        for path in wanted {
            if self.read.contains_key(&path) || self.reading.contains(&path) {
                continue;
            }
            match &self.send {
                Some(send) => {
                    self.reading.insert(path.clone());
                    let send = send.clone();
                    std::thread::spawn(move || {
                        let pixels = zyme_thumbs::picture(&path);
                        let _ = send.unbounded_send((path, pixels));
                    });
                }
                None => {
                    let pixels = zyme_thumbs::picture(&path);
                    self.done((path, pixels));
                }
            }
        }
        if let Some(Read::Shown(_, width, height)) = self.current().and_then(|path| self.read.get(path)) {
            self.camera.set_picture(*width, *height);
        }
    }

    /// A picture was read, or couldn't be. True when it's the one showing.
    fn done(&mut self, (path, pixels): Done) -> bool {
        self.reading.remove(&path);
        if !self.wanted().contains(&path) {
            return false;
        }
        let read = match pixels {
            Some(pixels) => {
                let (width, height) = (pixels.width(), pixels.height());
                let buffer = SharedPixelBuffer::clone_from_slice(pixels.as_raw(), width, height);
                Read::Shown(Image::from_rgba8(buffer), width, height)
            }
            None => Read::Failed,
        };
        let current = self.current() == Some(path.as_path());
        if current && let Read::Shown(_, width, height) = read {
            self.camera.set_picture(width, height);
        }
        self.read.insert(path, read);
        current
    }

    /// Left (back) or Right: the picture before or after in the order. At
    /// either end it stays.
    fn step(&mut self, forward: bool) -> bool {
        let at = if forward { self.at + 1 } else { self.at.wrapping_sub(1) };
        if at >= self.order.len() {
            return false;
        }
        self.at = at;
        self.load();
        true
    }

    fn key(&mut self, text: &str, fullscreen: bool) -> Then {
        let Some(key) = text.chars().next() else { return Then::Nothing };
        match key {
            _ if key == char::from(Key::LeftArrow) => shown(self.step(false)),
            _ if key == char::from(Key::RightArrow) => shown(self.step(true)),
            _ if key == char::from(Key::Escape) && fullscreen => Then::Fullscreen(false),
            _ if key == char::from(Key::Escape) => Then::Close,
            'f' | 'F' => Then::Fullscreen(!fullscreen),
            '+' | '=' => {
                self.camera.step(true);
                Then::Show
            }
            '-' | '_' | '−' => {
                self.camera.step(false);
                Then::Show
            }
            '0' => {
                self.camera.fit();
                Then::Show
            }
            '1' => {
                self.camera.one_to_one();
                Then::Show
            }
            _ => Then::Nothing,
        }
    }

    fn pressed(&mut self, x: f32, y: f32) {
        self.press = Some(((x, y), self.camera.origin()));
    }

    fn dragged(&mut self, x: f32, y: f32) {
        if let Some(((px, py), from)) = self.press {
            self.camera.pan(from, x - px, y - py);
        }
    }
}

/// Show when something changed.
fn shown(changed: bool) -> Then {
    if changed { Then::Show } else { Then::Nothing }
}

/// The pictures of `picture`'s folder as Files lists them by default: by
/// name, the way people count, dot files left out (unless it's one).
fn folder_order(picture: &Path) -> Vec<PathBuf> {
    let Some(dir) = picture.parent() else { return vec![picture.to_owned()] };
    let mut entries = listing::read(dir).unwrap_or_default();
    listing::sort(&mut entries, Column::Name, false);
    entries
        .into_iter()
        .filter(|entry| entry.viewable() && (!entry.hidden() || entry.path == picture))
        .map(|entry| entry.path)
        .collect()
}

/// Puts Look on screen.
fn present(app: &App, look: &Look) {
    let path = look.current();
    let name = path.and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    app.set_name(name.into());
    app.set_position(if look.order.len() > 1 {
        format!("{} / {}", look.at + 1, look.order.len()).into()
    } else {
        Default::default()
    });
    let read = path.and_then(|path| look.read.get(path));
    app.set_failed(matches!(read, Some(Read::Failed)));
    match read {
        Some(Read::Shown(image, width, height)) => {
            let camera = &look.camera;
            let ((x, y), zoom) = (camera.origin(), camera.zoom());
            app.set_picture(image.clone());
            app.set_ready(true);
            app.set_picture_x(x);
            app.set_picture_y(y);
            app.set_picture_width(*width as f32 * zoom);
            app.set_picture_height(*height as f32 * zoom);
            app.set_pixelated(camera.percent() > 100);
            app.set_zoom(format!("{}%", camera.percent()).into());
        }
        _ => {
            app.set_ready(false);
            app.set_zoom(Default::default());
        }
    }
}

/// Hooks the window's callbacks to Look, each showing what changed.
fn wire(app: &App, look: &Rc<RefCell<Look>>) {
    let (weak, shared) = (app.as_weak(), Rc::clone(look));
    app.on_resized(move |width, height| {
        let Some(app) = weak.upgrade() else { return };
        shared.borrow_mut().camera.set_view(width, height, app.window().scale_factor());
        present(&app, &shared.borrow());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(look));
    app.on_wheel(move |x, y, delta| {
        let Some(app) = weak.upgrade() else { return };
        shared.borrow_mut().camera.wheel((x, y), delta);
        present(&app, &shared.borrow());
    });
    let shared = Rc::clone(look);
    app.on_pressed(move |x, y| shared.borrow_mut().pressed(x, y));
    let (weak, shared) = (app.as_weak(), Rc::clone(look));
    app.on_dragged(move |x, y| {
        let Some(app) = weak.upgrade() else { return };
        shared.borrow_mut().dragged(x, y);
        present(&app, &shared.borrow());
    });
    let shared = Rc::clone(look);
    app.on_released(move || shared.borrow_mut().press = None);
    let (weak, shared) = (app.as_weak(), Rc::clone(look));
    app.on_dispatch(move |text| {
        let Some(app) = weak.upgrade() else { return false };
        let fullscreen = app.window().is_fullscreen();
        let then = shared.borrow_mut().key(&text, fullscreen);
        match then {
            Then::Show => present(&app, &shared.borrow()),
            Then::Fullscreen(on) => app.window().set_fullscreen(on),
            Then::Close => {
                let _ = app.window().hide();
            }
            Then::Nothing => return false,
        }
        true
    });
}

/// What the command line asks for.
#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    fullscreen: bool,
    /// The order is on standard input.
    order: bool,
    picture: Option<PathBuf>,
}

fn options(args: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Options, String> {
    let mut options = Options::default();
    for arg in args {
        match arg.to_str() {
            Some("--fullscreen") => options.fullscreen = true,
            Some("--order") => options.order = true,
            Some("-h" | "--help") => return Err(String::new()),
            Some(flag) if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            _ if options.picture.is_some() => return Err("one picture at a time".to_owned()),
            _ => options.picture = Some(PathBuf::from(arg)),
        }
    }
    if options.order && options.picture.is_none() {
        return Err("--order needs the picture it starts on".to_owned());
    }
    Ok(options)
}

fn main() -> ExitCode {
    let options = match options(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(err) => {
            if !err.is_empty() {
                eprintln!("zyme-look: {err}");
            }
            eprintln!("{USAGE}");
            return if err.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
        }
    };
    match run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-look: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: Options) -> Result<(), slint::PlatformError> {
    // Read before the window opens: Files writes it all at once and closes.
    let handed = if options.order {
        let mut bytes = Vec::new();
        if let Err(err) = std::io::stdin().read_to_end(&mut bytes) {
            eprintln!("zyme-look: can't read the order: {err}");
        }
        Some(look::decode(&bytes))
    } else {
        None
    };

    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let (send, mut done) = futures_channel::mpsc::unbounded();
    let shared = Rc::new(RefCell::new(Look::new(Some(send))));
    wire(&app, &shared);

    match options.picture {
        Some(picture) => {
            let picture = std::path::absolute(&picture).unwrap_or(picture);
            let order = handed.unwrap_or_else(|| folder_order(&picture));
            shared.borrow_mut().open(picture, order);
        }
        // Opened from the start menu: a picture chosen in Files' picker,
        // and its folder; none chosen closes Look.
        None => {
            let (weak, look) = (app.as_weak(), Rc::clone(&shared));
            slint::spawn_local(async move {
                let picked = zyme_app::pick_file("Open a picture", "pictures", &OPENS).await;
                let Some(app) = weak.upgrade() else { return };
                match picked {
                    Some(picture) => {
                        let order = folder_order(&picture);
                        look.borrow_mut().open(picture, order);
                        present(&app, &look.borrow());
                    }
                    None => {
                        let _ = app.window().hide();
                    }
                }
            })
            .map_err(|err| slint::PlatformError::Other(err.to_string()))?;
        }
    }
    present(&app, &shared.borrow());

    // Pictures read on their threads arrive here.
    let (weak, look) = (app.as_weak(), Rc::clone(&shared));
    slint::spawn_local(async move {
        while let Some(read) = std::future::poll_fn(|cx| Pin::new(&mut done).poll_next(cx)).await {
            let Some(app) = weak.upgrade() else { return };
            let current = look.borrow_mut().done(read);
            if current {
                present(&app, &look.borrow());
            }
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    if options.fullscreen {
        app.window().set_fullscreen(true);
    }
    app.run()
}

#[cfg(test)]
mod tests;
