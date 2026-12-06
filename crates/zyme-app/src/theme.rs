//! The theme ([219]): the ground every Zyme window is painted on, as
//! Settings ▸ Background's Theme chooses it and `settings.json`'s `"theme"`
//! area keeps it (`zyme_settings::theme`).
//!
//! ```json
//! "theme": { "ground": "#0047ab" }
//! ```
//!
//! A theme is its master colour, the ground: a shipped one or, since
//! [221], any colour. Everything else is a binding on it in `Theme`: the
//! ink (light on a dark ground, dark on a light one), muted (kept at least
//! 4.5:1 from the ground) and every shade of the ground (an Oklch lightness
//! offset that keeps its hue and chroma), so setting the ground moves the
//! lot. Absent, or not a colour, is Grey: `Theme`'s own `#1a1a1a`.
//!
//! [`init`](crate::init) reads the area once, before any window exists.
//! Each app hands the theme to its window straight after making it, before
//! it shows, and from then on [`follow`] keeps it in step ([230]). Slint
//! gives every window its own copy of a global and Rust can reach only the
//! globals a main .slint file exports, so each app's main file has
//! `export { Theme }` and its `main` one line, which paints the window now
//! and again whenever the theme changes:
//!
//! ```ignore
//! let app = App::new()?;
//! zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
//! ```
//!
//! The closure is where an app repaints what it works out from the theme
//! outside `Theme` (Viz's default board, read from `Theme.pasteboard`).
//!
//! **Following** is done once, here, as the shell follows the background:
//! the file's stamp (modified time, length, inode) is looked at every
//! [`EVERY`] on one Slint timer per process, the file is read only when the
//! stamp moved, and a window is painted only when its ground did. Only the
//! file is watched, so it works wherever `settings.json` is, on every
//! platform. The shell and Settings set their own grounds too, at once.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use slint::{Color, ComponentHandle, Timer, TimerMode};

/// The area's name in `settings.json`.
pub const AREA: &str = "theme";

/// Grey, the theme until one is chosen: `Theme.ground`'s own value.
pub const GREY: Color = Color::from_rgb_u8(0x1a, 0x1a, 0x1a);

/// The ground `init` read: `None` before it has, or with none stored.
static STORED: OnceLock<Option<Color>> = OnceLock::new();

/// Reads the user's stored theme, once: what [`init`](crate::init) does.
pub(crate) fn load() {
    STORED.get_or_init(|| settings_file().and_then(|file| stored_ground(&file)));
}

/// Reads the theme from `file` instead of the user's `settings.json`, as
/// [`init`](crate::init) would: for a test, which mustn't read the real one.
/// Like `init`, only the first read in a process counts.
pub fn load_from(file: &Path) {
    STORED.get_or_init(|| stored_ground(file));
}

/// The ground to paint a window on: the stored theme's, as [`init`](crate::init)
/// read it, or Grey when none is stored (or `init` hasn't run, as in a
/// test).
pub fn ground() -> Color {
    STORED.get().copied().flatten().unwrap_or(GREY)
}

/// How often a followed window looks at the settings file: as often as the
/// shell follows the background (`zyme-shell`'s `WALLPAPER_EVERY`) and
/// `zyme-session --follow` the session's.
pub const EVERY: Duration = Duration::from_millis(500);

/// What a file's metadata says about whether it changed: compared, not
/// read. A store write renames a new file in, so the inode moves too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
    inode: u64,
}

impl Stamp {
    /// The file's stamp now, `None` while it's missing.
    fn of(file: &Path) -> Option<Stamp> {
        let meta = fs::metadata(file).ok()?;
        #[cfg(unix)]
        let inode = std::os::unix::fs::MetadataExt::ino(&meta);
        #[cfg(not(unix))]
        let inode = 0;
        Some(Stamp { modified: meta.modified().ok(), len: meta.len(), inode })
    }
}

/// One window's view of a settings file: the stamp and the value last seen
/// (the ground here, the windows' opacity in [`transparency`](crate::transparency)).
#[derive(Debug)]
struct Watch<T> {
    file: Option<PathBuf>,
    stamp: Option<Stamp>,
    value: T,
    /// The value a file keeps, its default where the file has none.
    read: fn(&Path) -> T,
}

impl<T: Clone + PartialEq> Watch<T> {
    /// Reads `file` now: with none (no config folder) it's `absent` for
    /// good.
    fn new(file: Option<PathBuf>, read: fn(&Path) -> T, absent: T) -> Watch<T> {
        let stamp = file.as_deref().and_then(Stamp::of);
        let value = file.as_deref().map_or(absent, read);
        Watch { file, stamp, value, read }
    }

    /// The new value when it changed since the last look: one `stat` when
    /// the file didn't, one read when it did.
    fn changed(&mut self) -> Option<T> {
        let file = self.file.as_deref()?;
        let stamp = Stamp::of(file);
        if stamp == self.stamp {
            return None;
        }
        self.stamp = stamp;
        let value = (self.read)(file);
        (value != self.value).then(|| {
            self.value = value.clone();
            value
        })
    }
}

/// A followed window's look at the file: false once the window is gone.
type Follower = Box<dyn FnMut() -> bool>;

thread_local! {
    /// Every window followed on this (the UI) thread, and the one timer
    /// that looks for them all.
    static FOLLOWERS: RefCell<Vec<Follower>> = const { RefCell::new(Vec::new()) };
    static TICK: Timer = Timer::default();
}

/// Paints `window` with the user's theme now, through `paint`, and again
/// whenever Settings changes it, for as long as the window lives: the one
/// line each app's `main` has for its theme. `paint` sets the window's
/// `Theme.ground` (the app's own `Theme`, which only it can name) and
/// repaints whatever the app works out from the theme outside `Theme`.
pub fn follow<C: ComponentHandle + 'static>(window: &C, paint: impl Fn(&C, Color) + 'static) {
    follow_file(window, settings_file(), paint);
}

/// [`follow`], watching `file` instead of the user's `settings.json`: for a
/// test, which mustn't touch the real one.
///
/// It also gives the window the title bar the file asks for
/// ([`title_bar`](crate::title_bar)), once, before the window shows: every
/// app calls this for its window, so every app gets the bar with no code of
/// its own; and the look ([`look`](crate::look), [354]), now and whenever it
/// changes, the same way, which the app needn't name either, with the custom theme's
/// pictures ([`custom_theme`](crate::custom_theme), [479]) for its theme and ground, and
/// their inks ([482]).
pub fn follow_file<C: ComponentHandle + 'static>(
    window: &C,
    file: Option<PathBuf>,
    paint: impl Fn(&C, Color) + 'static,
) {
    crate::title_bar::fit(window, file.as_deref());
    follow_value(window, file.clone(), crate::look::stored, crate::look::Look::Original, |window, look| {
        crate::look::show(window, look);
    });
    follow_value(window, file.clone(), crate::custom_theme::wanted, None, |window, wanted| {
        let pictures = wanted.map(|wanted| crate::custom_theme::wanted_pictures(&wanted));
        crate::custom_theme::show(window, pictures.as_deref());
    });
    follow_value(window, file, ground_or_grey, GREY, paint);
}

/// The ground a settings file keeps, Grey where it keeps none.
fn ground_or_grey(file: &Path) -> Color {
    stored_ground(file).unwrap_or(GREY)
}

/// Paints `window` with what `read` finds in `file` now, and again on the
/// shared tick whenever it changes, for as long as the window lives: what
/// [`follow`] and [`transparency::follow`](crate::transparency::follow) are.
/// `absent` is the value with no file to watch.
pub(crate) fn follow_value<C: ComponentHandle + 'static, T: Clone + PartialEq + 'static>(
    window: &C,
    file: Option<PathBuf>,
    read: fn(&Path) -> T,
    absent: T,
    paint: impl Fn(&C, T) + 'static,
) {
    let mut watch = Watch::new(file, read, absent);
    paint(window, watch.value.clone());
    let weak = window.as_weak();
    let follower: Follower = Box::new(move || {
        let Some(window) = weak.upgrade() else { return false };
        if let Some(value) = watch.changed() {
            paint(&window, value);
        }
        true
    });
    FOLLOWERS.with_borrow_mut(|followers| followers.push(follower));
    TICK.with(|timer| {
        if !timer.running() {
            timer.start(TimerMode::Repeated, EVERY, tick);
        }
    });
}

/// The timer's tick: every followed window looks at its file, and those
/// gone are dropped. Taken out while they run, so a `paint` that follows
/// another window doesn't find the list borrowed.
pub(crate) fn tick() {
    let mut followers = FOLLOWERS.take();
    followers.retain_mut(|follower| follower());
    FOLLOWERS.with_borrow_mut(|added| {
        followers.append(added);
        *added = followers;
    });
}

/// `<config>/zyme/settings.json`, where `zyme_settings::Store` keeps it.
pub(crate) fn settings_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("zyme").join("settings.json"))
}

/// The ground a settings file keeps in its `"theme"` area: `None` when the
/// file, the area or the field is missing, or isn't a colour.
pub fn stored_ground(file: &Path) -> Option<Color> {
    let bytes = fs::read(file).ok()?;
    let settings: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    parse_hex(settings.get(AREA)?.get("ground")?.as_str()?)
}

/// `#rrggbb` or `#rgb` (the `#` may be left out, either case), as
/// `zyme_settings::background::parse_hex` reads it.
pub fn parse_hex(text: &str) -> Option<Color> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if !digits.is_ascii() {
        return None;
    }
    let byte = |pair: &str| u8::from_str_radix(pair, 16).ok();
    match digits.len() {
        6 => Some(Color::from_rgb_u8(byte(&digits[0..2])?, byte(&digits[2..4])?, byte(&digits[4..6])?)),
        3 => {
            let one = |i: usize| byte(&digits[i..=i]).map(|v| v * 17);
            Some(Color::from_rgb_u8(one(0)?, one(1)?, one(2)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a `settings.json`, gone after.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-app-theme-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn settings(&self, json: &str) -> PathBuf {
            let file = self.0.join("settings.json");
            fs::write(&file, json).expect("write");
            file
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_area_gives_the_ground_and_absent_is_grey() {
        let scratch = Scratch::new("area");
        let blue = scratch.settings(r##"{"background": {"logo": true}, "theme": {"ground": "#0047AB"}}"##);
        assert_eq!(stored_ground(&blue), Some(Color::from_rgb_u8(0x00, 0x47, 0xab)));
        for absent in [r#"{}"#, r#"{"theme": {}}"#, r#"{"theme": {"ground": "blue"}}"#, r#"{"theme": 3}"#, "not json"] {
            let file = scratch.settings(absent);
            assert_eq!(stored_ground(&file), None, "{absent}");
        }
        assert_eq!(stored_ground(&scratch.0.join("missing.json")), None);
        // Nothing read (no init, as here): Grey.
        assert_eq!(ground(), GREY);
    }

    #[test]
    fn a_watch_sees_only_a_new_ground() {
        let scratch = Scratch::new("watch");
        let file = scratch.settings(r##"{"theme": {"ground": "#0047ab"}}"##);
        let mut watch = Watch::new(Some(file.clone()), ground_or_grey, GREY);
        let blue = Color::from_rgb_u8(0x00, 0x47, 0xab);
        assert_eq!(watch.value, blue);
        assert_eq!(watch.changed(), None, "an unchanged file is one stat");

        // Written again, renamed in as the store writes, with the same
        // ground and a new background: read, but nothing to paint.
        let renamed = scratch.0.join("settings.json.new");
        fs::write(&renamed, r##"{"background": {"logo": false}, "theme": {"ground": "#0047ab"}}"##).expect("write");
        fs::rename(&renamed, &file).expect("rename");
        assert_eq!(watch.changed(), None);

        // A new ground is seen once.
        fs::write(&renamed, r##"{"theme": {"ground": "#8a3b2e", "own_colour": "#8a3b2e"}}"##).expect("write");
        fs::rename(&renamed, &file).expect("rename");
        let rust = Color::from_rgb_u8(0x8a, 0x3b, 0x2e);
        assert_eq!(watch.changed(), Some(rust));
        assert_eq!(watch.changed(), None);

        // The file gone is Grey; no file to watch never changes.
        fs::remove_file(&file).expect("remove");
        assert_eq!(watch.changed(), Some(GREY));
        let mut none = Watch::new(None, ground_or_grey, GREY);
        assert_eq!((none.value, none.changed()), (GREY, None));
    }

    #[test]
    fn hex_reads() {
        assert_eq!(parse_hex("1a1a1a"), Some(GREY));
        assert_eq!(parse_hex(" #fff "), Some(Color::from_rgb_u8(255, 255, 255)));
        for bad in ["", "#", "#12345", "#gggggg", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
