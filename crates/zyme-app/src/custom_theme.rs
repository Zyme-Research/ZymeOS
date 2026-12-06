//! Custom themes ([479], [482], [488]): the third look, where the chrome
//! (title bars and frames, buttons, menus and panels, the app's ground and
//! side panels, and the shell's bars, start key and taskbar cells) is drawn
//! from one picture, the theme's sheet, cut into elements and nine-sliced,
//! shown as made or, with its Tint on, re-tinted live by the ground, over
//! Original's layout and measures ([490]). Every element a sheet has
//! nothing for is drawn as Original draws it ([`look`](crate::look)).
//!
//! ```json
//! "theme": { "ground": "#2b241c", "look": "custom", "custom": "rust paper",
//!            "custom_made_with": { "rust paper": "#2b241c" } }
//! ```
//!
//! **A theme is one PNG**, `<name>.png`, looked for first in `~/Themes/`
//! (where Z exports a sheet made from the template, beside its editable
//! `<name>.zyme`), then in
//! `/usr/share/zyme/themes/`, where shipped themes would be installed
//! (none ships now, [489]); a name found in the first wins. Sharing a theme
//! is sharing the PNG. With no theme named, or one not found, the custom
//! look is Original ([`crate::look::stored`], [490]).
//!
//! **The sheet** is [`SHEET`], 1920 × 1200: a 960 × 600 desktop at 2×. Every
//! element is a fixed rectangle on it with fixed insets ([`ELEMENTS`], the
//! one table: nothing about the layout is in the file). A PNG of another
//! size is scaled to the sheet first. The template Z opens
//! ([`guides`]) outlines and names each rectangle and its insets.
//!
//! **Tint, the hue pass.** Off by default: the pictures are shown exactly
//! as made. A plain PNG doesn't say which ground it was made on, so when
//! a theme's Tint is switched on Settings records the ground in use
//! (`custom_made_with`), and on any other ground every picture's hue turns
//! by the difference in Oklch hue between the two, its chroma scaled by
//! their chroma ratio (held to 0..=2), in memory. With nothing recorded
//! (Tint off) the pictures are shown as they are, and their ink is read
//! from them untinted.
//!
//! **Ink.** For every element that carries text, the tinted picture is
//! measured over the band text sits in ([`Reading`]): the dark or the light
//! ink, whichever reads better on the band's worst spots (its lightest and
//! its darkest tenth, so a bright streak or a dark blot under a label
//! counts), and a wash behind the text only where that's still under 3:1
//! or the band is busy ([`BUSY`]).
//! `CustomTheme` in `@zyme/theme.slint` gives each element's ink, muted ink and
//! wash (`CustomTheme.button-ink`).
//!
//! **Cost.** The sheet is read, cut and tinted once per process for each
//! theme and ground ([`pictures`] keeps the last), on the UI thread, and
//! every window, and every control in it, shares the same images.
//!
//! **How a window gets them.** As with the look, this crate can't name an
//! app's own globals, only Slint's items: `AppWindow` has a hidden image per
//! element an app draws ([`WINDOW`]), and [`show`] sets each one's picture,
//! its insets in its four clip fields and its ink and wash in its two
//! alignments; the window hands them on to its `CustomTheme`.
//! [`theme::follow`](crate::theme::follow) does it, now and whenever the look,
//! the theme or the ground changes. The shell, which has no `AppWindow`,
//! sets its own `CustomTheme` from [`pictures`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use i_slint_core::item_tree::ItemRc;
use i_slint_core::items::{ClippedImage, ImageHorizontalAlignment, ImageVerticalAlignment};
use i_slint_core::window::WindowInner;
use image::RgbaImage;
use slint::{Color, ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::look::Look;
use crate::theme::{AREA, parse_hex};

/// The field in the `"theme"` area naming the theme.
pub const FIELD: &str = "custom";

/// The field in the `"theme"` area recording, by theme, the ground it was
/// first chosen on: the one it was made with, as far as anyone knows.
pub const MADE_WITH: &str = "custom_made_with";

/// The sheet's size in pixels: a 960 × 600 desktop at 2×.
pub const SHEET: (u32, u32) = (1920, 1200);

/// One element's place on the sheet, and its insets in the sheet's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Element {
    /// Its id: `CustomTheme`'s property, and the template's label.
    pub id: &'static str,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// The corners' sizes: top, right, bottom, left. Halved on screen.
    pub insets: [u32; 4],
    /// Whether text is drawn on it, so it gets an ink of its own.
    pub text: bool,
}

const fn element(id: &'static str, [x, y, width, height]: [u32; 4], insets: [u32; 4], text: bool) -> Element {
    Element { id, x, y, width, height, insets, text }
}

/// Every element, laid out as a desktop, close to [480]'s sheet: the top bar
/// across the top; a window, its title bar over its frame, and in the frame
/// the app's left panel, its ground and its right panel; a button at rest
/// and one pressed under it; a menu and a panel to the right; and along the
/// bottom the start key, a task cell and the taskbar. No two overlap but
/// the window's areas, which sit in the frame's middle as they do in a
/// window. The bars, the title bar, the button, the start key and the task
/// cell are Original's heights at 2× ([490]: custom themes are drawn over
/// Original): the top bar and the taskbar 44px, the title bar 20px, a
/// button 30px, the start key 52 × 44px and a task cell 44px square.
pub const ELEMENTS: [Element; 13] = [
    element("top-bar", [0, 0, 1920, 88], [12, 24, 12, 24], true),
    element("title-bar", [200, 120, 1160, 40], [10, 20, 10, 20], true),
    element("frame", [200, 160, 1160, 664], [12, 8, 12, 8], false),
    element("side-left", [216, 200, 240, 608], [16, 16, 16, 16], true),
    element("app-ground", [472, 200, 624, 608], [16, 16, 16, 16], true),
    element("side-right", [1112, 200, 232, 608], [16, 16, 16, 16], true),
    element("button", [280, 880, 240, 60], [12, 12, 12, 12], true),
    element("button-pressed", [560, 880, 240, 60], [12, 12, 12, 12], true),
    element("menu", [1420, 120, 440, 440], [16, 16, 16, 16], true),
    element("panel", [1420, 600, 440, 440], [16, 16, 16, 16], true),
    element("start-key", [0, 1112, 104, 88], [14, 14, 14, 14], true),
    element("task-cell", [120, 1112, 88, 88], [14, 14, 14, 14], true),
    element("taskbar", [224, 1112, 1696, 88], [16, 24, 16, 24], true),
];

/// The elements an app window draws, in the order of `AppWindow`'s hidden
/// slots: keep the two in step.
pub const WINDOW: [&str; 9] =
    ["frame", "title-bar", "button", "button-pressed", "menu", "panel", "app-ground", "side-left", "side-right"];

/// The two inks, as `Theme.dark-ink` and `Theme.light-ink` have them.
pub const DARK_INK: [u8; 3] = [0x1a, 0x1a, 0x1a];
pub const LIGHT_INK: [u8; 3] = [0xe9, 0xe9, 0xe3];

/// The least contrast the better ink may have against a band's worst
/// spots ([`EXTREMES`]) before the wash goes behind the text.
pub const LEAST_CONTRAST: f32 = 3.0;

/// A band is busy, and washed whatever its average, when its luminance's
/// standard deviation is over this: about where a picture's lights and
/// darks are far enough apart that text over them breaks up (a grained
/// paper is under 0.02; a photograph's detail, half black and half white
/// stripes, are 0.2 to 0.5).
pub const BUSY: f32 = 0.12;

/// The share of a band's pixels, at each end of its luminance, that the ink
/// is judged against: its lightest tenth and its darkest tenth, each by its
/// mean luminance.
pub const EXTREMES: f32 = 0.1;

/// How much of the other ink a wash is, as `CustomTheme`'s washes draw it: at
/// this, the ink reads at 3:1 or more over any pixel at all.
pub const WASH: f32 = 0.55;

/// One element's picture, tinted for the ground, its insets in its own
/// pixels (top, right, bottom, left), and how its text is drawn.
#[derive(Clone)]
pub struct Picture {
    pub image: Image,
    pub insets: [u32; 4],
    /// The light ink, else the dark.
    pub light: bool,
    /// A wash behind the text.
    pub wash: bool,
}

/// A theme's pictures for one ground, by element id.
#[derive(Clone, Default)]
pub struct Pictures {
    pictures: HashMap<&'static str, Picture>,
}

impl Pictures {
    /// The element's picture, if the theme has one.
    pub fn get(&self, element: &str) -> Option<&Picture> {
        self.pictures.get(element)
    }

    /// Whether the theme has no pictures at all (or wasn't found).
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }
}

/// The settings file's `"theme"` area, if it reads.
fn area(file: &Path) -> Option<serde_json::Value> {
    let bytes = fs::read(file).ok()?;
    let settings: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    settings.get(AREA).cloned()
}

/// The theme a settings file names: none when the file, the area or the
/// field is missing, or the name isn't a plain file name ([489]: nothing
/// stands in for it).
pub fn stored_name(file: &Path) -> Option<String> {
    area(file).and_then(|theme| theme.get(FIELD)?.as_str().map(str::to_owned)).filter(|name| plain(name))
}

/// The ground recorded for the theme `name` in a settings file, if any.
pub fn stored_made_with(file: &Path, name: &str) -> Option<Color> {
    area(file)?.get(MADE_WITH)?.get(name)?.as_str().and_then(parse_hex)
}

/// What a theme's pictures are drawn for: its name, the ground it was made
/// with (the ground itself while none is recorded, so it's shown as it
/// is), and the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub name: String,
    pub made_with: Color,
    pub ground: Color,
}

/// What a settings file asks the windows to draw from while the look is a
/// custom theme (one named and found), else nothing.
pub fn wanted(file: &Path) -> Option<Wanted> {
    if crate::look::stored(file) != Look::Custom {
        return None;
    }
    let name = stored_name(file)?;
    let ground = crate::theme::stored_ground(file).unwrap_or(crate::theme::GREY);
    let made_with = stored_made_with(file, &name).unwrap_or(ground);
    Some(Wanted { name, made_with, ground })
}

/// Whether `name` is a theme's own name: nothing hidden, nothing that
/// reaches elsewhere.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\'])
}

/// The person's own themes folder, `~/Themes` ([488]): where Z exports a
/// sheet, beside the `.zyme` it was made from. Created on first use, by
/// whoever writes there first.
pub fn user_folder() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join("Themes"))
}

/// Whether the theme `name` is the person's own, in [`user_folder`]: one
/// they can delete.
pub fn is_users(name: &str) -> bool {
    user_folder().is_some_and(|folder| find_in(&[folder], name).is_some())
}

/// Where shipped themes are installed: read still, though none ships now
/// ([489]).
pub const SYSTEM_FOLDER: &str = "/usr/share/zyme/themes";

/// A themes folder only tests add, last: the fixture's
/// (`testing::fixture_themes`).
#[cfg(any(test, feature = "testing"))]
pub(crate) static TEST_FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Where themes are looked for, first to last.
pub fn folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = user_folder().into_iter().collect();
    folders.push(PathBuf::from(SYSTEM_FOLDER));
    #[cfg(any(test, feature = "testing"))]
    folders.extend(TEST_FOLDER.get().cloned());
    folders
}

/// The theme's name for a file in a themes folder: its stem, if it's a PNG.
fn theme_name(path: &Path) -> Option<String> {
    let is_png = path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    let name = path.file_stem()?.to_str()?;
    (is_png && path.is_file() && plain(name)).then(|| name.to_owned())
}

/// The sheet of the theme named `name`: the first folder's with one.
pub fn find(name: &str) -> Option<PathBuf> {
    find_in(&folders(), name)
}

/// [`find`] in `folders`.
pub fn find_in(folders: &[PathBuf], name: &str) -> Option<PathBuf> {
    if !plain(name) {
        return None;
    }
    folders.iter().map(|folder| folder.join(format!("{name}.png"))).find(|file| file.is_file())
}

/// Every theme there is, by name, sorted, each once.
pub fn installed() -> Vec<String> {
    installed_in(&folders())
}

/// [`installed`] in `folders`.
pub fn installed_in(folders: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flatten()
        .flatten()
        .filter_map(|entry| theme_name(&entry.path()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// A picture as the sheet: as it is at [`SHEET`]'s size, else scaled to it.
pub fn to_sheet(picture: RgbaImage) -> RgbaImage {
    let (width, height) = SHEET;
    if picture.dimensions() == SHEET {
        picture
    } else {
        image::imageops::resize(&picture, width, height, image::imageops::FilterType::Triangle)
    }
}

/// Reads the sheet at `file`, cuts it into its elements and tints each for
/// `ground` from `made_with`, uncached: what [`pictures`] does once per
/// ground. An element the sheet leaves fully clear is no picture; a sheet
/// that won't read is none at all.
pub fn load(file: &Path, made_with: Color, ground: Color) -> Pictures {
    let Ok(picture) = image::open(file) else { return Pictures::default() };
    cut(&to_sheet(picture.into_rgba8()), made_with, ground)
}

/// The sheet cut into its elements, each tinted and read for its ink.
pub fn cut(sheet: &RgbaImage, made_with: Color, ground: Color) -> Pictures {
    let turn = Turn::between(made_with, ground);
    let under = [ground.red(), ground.green(), ground.blue()];
    let pictures = ELEMENTS
        .iter()
        .filter_map(|element| {
            let mut rgba =
                image::imageops::crop_imm(sheet, element.x, element.y, element.width, element.height).to_image();
            if rgba.pixels().all(|pixel| pixel.0[3] == 0) {
                return None;
            }
            if let Some(turn) = turn {
                turn.apply(&mut rgba);
            }
            let reading = Reading::of(&rgba, element.insets, under);
            let (width, height) = rgba.dimensions();
            let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), width, height);
            let picture = Picture {
                image: Image::from_rgba8(buffer),
                insets: element.insets,
                light: reading.light,
                wash: element.text && reading.wash,
            };
            Some((element.id, picture))
        })
        .collect();
    Pictures { pictures }
}

/// What an element's picture says about the text on it: measured over the
/// band text sits in, the middle 60% of its height across the width
/// inside its insets, each pixel over the ground by its alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The light ink reads better than the dark.
    pub light: bool,
    /// The better ink's worse contrast against the band's lightest and
    /// darkest tenth ([`EXTREMES`]).
    pub contrast: f32,
    /// The standard deviation of the band's luminance.
    pub spread: f32,
    /// Under [`LEAST_CONTRAST`] or over [`BUSY`]: washed.
    pub wash: bool,
}

impl Reading {
    pub fn of(rgba: &RgbaImage, [_, right, _, left]: [u32; 4], under: [u8; 3]) -> Reading {
        let (width, height) = rgba.dimensions();
        let (top, bottom) = (height / 5, height - height / 5);
        let (from, to) = if left + right < width { (left, width - right) } else { (0, width) };
        let mut lums: Vec<f32> = (top..bottom.max(top + 1).min(height))
            .flat_map(|y| (from..to).map(move |x| (x, y)))
            .map(|(x, y)| luminance(over(rgba.get_pixel(x, y).0, under)))
            .collect();
        if lums.is_empty() {
            lums.push(luminance(under));
        }
        lums.sort_unstable_by(f32::total_cmp);
        let count = lums.len() as f64;
        let mean = lums.iter().copied().map(f64::from).sum::<f64>() / count;
        let squares = lums.iter().copied().map(|lum| f64::from(lum) * f64::from(lum)).sum::<f64>() / count;
        // Held to f32's range: luminance is 0..=1.
        let spread = (squares - mean * mean).max(0.0).sqrt() as f32;
        // The worst spots: the darkest and the lightest tenth, at least one
        // pixel each, by their mean.
        let tenth = ((lums.len() as f32 * EXTREMES).ceil() as usize).clamp(1, lums.len());
        let average = |spots: &[f32]| spots.iter().sum::<f32>() / spots.len() as f32;
        let (darkest, lightest) = (average(&lums[..tenth]), average(&lums[lums.len() - tenth..]));
        let worse = |ink: [u8; 3]| {
            let ink = luminance(ink);
            contrast(ink, darkest).min(contrast(ink, lightest))
        };
        let (dark, light) = (worse(DARK_INK), worse(LIGHT_INK));
        let best = dark.max(light);
        Reading { light: light > dark, contrast: best, spread, wash: best < LEAST_CONTRAST || spread > BUSY }
    }
}

/// A pixel over an opaque colour, by its alpha.
pub fn over([r, g, b, alpha]: [u8; 4], [ur, ug, ub]: [u8; 3]) -> [u8; 3] {
    let mix = |top: u8, bottom: u8| {
        let alpha = u32::from(alpha);
        // At most 255 · 255 + 127 over 255: a u8.
        u8::try_from((u32::from(top) * alpha + u32::from(bottom) * (255 - alpha) + 127) / 255).unwrap_or(u8::MAX)
    };
    [mix(r, ur), mix(g, ug), mix(b, ub)]
}

/// An sRGB colour's relative luminance (WCAG 2).
pub fn luminance([r, g, b]: [u8; 3]) -> f32 {
    // Every channel's linear light, worked out once: a sheet is millions
    // of pixels.
    static LINEAR: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let table = LINEAR.get_or_init(|| std::array::from_fn(|channel| linear(u8::try_from(channel).unwrap_or(u8::MAX))));
    0.2126 * table[usize::from(r)] + 0.7152 * table[usize::from(g)] + 0.0722 * table[usize::from(b)]
}

/// The contrast ratio between two luminances (WCAG 2).
pub fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A theme's name and the grounds its pictures were tinted from and for.
type Tinted = (String, Color, Color);

thread_local! {
    /// The last theme and grounds tinted on this (the UI) thread, and its
    /// pictures, shared by every window.
    static LAST: RefCell<Option<(Tinted, Rc<Pictures>)>> = const { RefCell::new(None) };
}

/// The theme named `name`'s pictures, tinted for `ground` from
/// `made_with`: read, cut and tinted once for each, and shared after. A
/// theme not found has none, so every element is drawn as Tight bevel
/// draws it.
pub fn pictures(name: &str, made_with: Color, ground: Color) -> Rc<Pictures> {
    let key = (name.to_owned(), made_with, ground);
    LAST.with_borrow_mut(|last| {
        if let Some((seen, pictures)) = last.as_ref()
            && *seen == key
        {
            return Rc::clone(pictures);
        }
        let pictures = Rc::new(find(name).map(|file| load(&file, made_with, ground)).unwrap_or_default());
        *last = Some((key, Rc::clone(&pictures)));
        pictures
    })
}

/// [`pictures`] for what a settings file wants.
pub fn wanted_pictures(wanted: &Wanted) -> Rc<Pictures> {
    pictures(&wanted.name, wanted.made_with, wanted.ground)
}

/// Gives `window` the pictures (none: every element as Tight bevel draws
/// it, as under the other looks): its `AppWindow`'s hidden slots take them,
/// and the window's `CustomTheme` follows. Does nothing to a window not on
/// `AppWindow`.
pub fn show(window: &impl ComponentHandle, pictures: Option<&Pictures>) {
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    let mut child = root.first_child();
    let mut slots = WINDOW.iter();
    while let Some(item) = child {
        if let Some(slot) = item.downcast::<ClippedImage>() {
            let Some(element) = slots.next() else { break };
            let slot = slot.as_pin_ref();
            let picture = pictures.and_then(|pictures| pictures.get(element));
            let [top, right, bottom, left] = picture.map_or([0; 4], |picture| picture.insets);
            let clip = |inset: u32| i32::try_from(inset).unwrap_or(i32::MAX);
            slot.source.set(picture.map(|picture| picture.image.clone()).unwrap_or_default());
            slot.source_clip_x.set(clip(top));
            slot.source_clip_y.set(clip(right));
            slot.source_clip_width.set(clip(bottom));
            slot.source_clip_height.set(clip(left));
            let light = picture.is_some_and(|picture| picture.light);
            let wash = picture.is_some_and(|picture| picture.wash);
            slot.horizontal_alignment.set(if light {
                ImageHorizontalAlignment::Right
            } else {
                ImageHorizontalAlignment::Center
            });
            slot.vertical_alignment.set(if wash {
                ImageVerticalAlignment::Bottom
            } else {
                ImageVerticalAlignment::Center
            });
        }
        child = item.next_sibling();
    }
    i_slint_core::properties::ChangeTracker::run_change_handlers();
}

/// One slot as [`shown`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub element: &'static str,
    pub width: u32,
    pub insets: [u32; 4],
    pub light: bool,
    pub wash: bool,
}

/// The pictures `window` shows now, by element: for a test. Empty for a
/// window not on `AppWindow`.
pub fn shown(window: &impl ComponentHandle) -> Vec<Shown> {
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    let mut child = root.first_child();
    let mut slots = WINDOW.iter();
    let mut shown = Vec::new();
    while let Some(item) = child {
        if let Some(slot) = item.downcast::<ClippedImage>() {
            let Some(&element) = slots.next() else { break };
            let slot = slot.as_pin_ref();
            let inset = |value: i32| u32::try_from(value).unwrap_or_default();
            shown.push(Shown {
                element,
                width: slot.source().size().width,
                insets: [
                    inset(slot.source_clip_x()),
                    inset(slot.source_clip_y()),
                    inset(slot.source_clip_width()),
                    inset(slot.source_clip_height()),
                ],
                light: slot.horizontal_alignment() == ImageHorizontalAlignment::Right,
                wash: slot.vertical_alignment() == ImageVerticalAlignment::Bottom,
            });
        }
        child = item.next_sibling();
    }
    shown
}

/// The template's guides ([482]): on a clear sheet, each element's
/// rectangle outlined and named, and its insets dashed inside it. What Z's
/// template carries as its guides layer, which an export leaves out.
pub fn guides() -> RgbaImage {
    const OUTLINE: [u8; 4] = [0xe0, 0x1e, 0x8c, 0xff];
    const INSET: [u8; 4] = [0x14, 0x9c, 0xd8, 0xff];
    let (width, height) = SHEET;
    let mut sheet = RgbaImage::new(width, height);
    for element in ELEMENTS {
        let (x0, y0, x1, y1) = (element.x, element.y, element.x + element.width - 1, element.y + element.height - 1);
        // The rectangle, 2px inside its edge.
        for x in x0..=x1 {
            for y in [y0, y0 + 1, y1 - 1, y1] {
                sheet.put_pixel(x, y, image::Rgba(OUTLINE));
            }
        }
        for y in y0..=y1 {
            for x in [x0, x0 + 1, x1 - 1, x1] {
                sheet.put_pixel(x, y, image::Rgba(OUTLINE));
            }
        }
        // The insets, dashed 6 on 6.
        let [top, right, bottom, left] = element.insets;
        let dashed = |at: u32| (at / 6).is_multiple_of(2);
        for x in (x0..=x1).filter(|x| dashed(*x)) {
            for y in [y0 + top, y1 - bottom] {
                sheet.put_pixel(x, y, image::Rgba(INSET));
            }
        }
        for y in (y0..=y1).filter(|y| dashed(*y)) {
            for x in [x0 + left, x1 - right] {
                sheet.put_pixel(x, y, image::Rgba(INSET));
            }
        }
        // Its name, inside its insets, as large as fits there (else
        // inside its edge).
        let label = element.id.to_uppercase();
        let fits = |x: u32, y: u32, scale: u32| y + 7 * scale < y1 && x + text_width(&label, scale) < x1;
        let place = [3, 2, 1]
            .into_iter()
            .map(|scale| (x0 + left + 6, y0 + top + 6, scale))
            .chain([2, 1].into_iter().map(|scale| (x0 + 6, y0 + 6, scale)))
            .find(|&(x, y, scale)| fits(x, y, scale));
        if let Some((x, y, scale)) = place {
            draw_text(&mut sheet, &label, x, y, scale, OUTLINE);
        }
    }
    sheet
}

/// A gallery thumbnail's size ([488]): a mini desktop, 16:10 as the sheet.
pub const THUMBNAIL: (u32, u32) = (112, 70);

/// How much larger than [`THUMBNAIL`] a thumbnail is drawn before it's
/// scaled down, so its edges are smooth.
const THUMBNAIL_OVER: u32 = 4;

/// Where each element of the mini desktop stands, on a canvas
/// [`THUMBNAIL_OVER`] times [`THUMBNAIL`], in Original's layout ([490]): the
/// top bar; a window, its frame behind it all, its title bar along its top
/// and under that, edge to edge, the side panels and the app's ground with
/// a button on it; and the taskbar the top bar's height, the start key and
/// a task cell on it at its left. Drawn in this order.
const MINI: [(&str, [u32; 4]); 10] = [
    ("top-bar", [0, 0, 448, 20]),
    ("frame", [56, 36, 280, 204]),
    ("title-bar", [56, 36, 280, 10]),
    ("side-left", [56, 46, 56, 194]),
    ("app-ground", [112, 46, 168, 194]),
    ("side-right", [280, 46, 56, 194]),
    ("button", [140, 214, 68, 14]),
    ("taskbar", [0, 260, 448, 20]),
    ("start-key", [0, 260, 24, 20]),
    ("task-cell", [24, 260, 20, 20]),
];

/// A theme's sheet cut down to a mini desktop ([488]), for Settings'
/// gallery: over `ground`, each element of [`MINI`] nine-sliced from the
/// sheet, an element the sheet leaves clear left out, then scaled to
/// [`THUMBNAIL`]. Drawn as made, or, with `made_with` (the theme's Tint
/// on, [489]), tinted for `ground` from it as the windows draw it. Made
/// from the sheet each time it's wanted; the caller keeps it in memory,
/// and nothing is stored.
pub fn thumbnail(sheet: &RgbaImage, [r, g, b]: [u8; 3], made_with: Option<[u8; 3]>) -> RgbaImage {
    let (width, height) = THUMBNAIL;
    let mut canvas =
        RgbaImage::from_pixel(width * THUMBNAIL_OVER, height * THUMBNAIL_OVER, image::Rgba([r, g, b, 255]));
    let turn =
        made_with.and_then(|[mr, mg, mb]| Turn::between(Color::from_rgb_u8(mr, mg, mb), Color::from_rgb_u8(r, g, b)));
    for (id, [x, y, w, h]) in MINI {
        let Some(element) = ELEMENTS.iter().find(|element| element.id == id) else { continue };
        let mut picture =
            image::imageops::crop_imm(sheet, element.x, element.y, element.width, element.height).to_image();
        if picture.pixels().all(|pixel| pixel.0[3] == 0) {
            continue;
        }
        if let Some(turn) = turn {
            turn.apply(&mut picture);
        }
        nine_slice(&mut canvas, &picture, element.insets, [x, y, w, h]);
    }
    image::imageops::resize(&canvas, width, height, image::imageops::FilterType::Triangle)
}

/// Draws `picture` over `canvas` into `rect`, nine-sliced: its corners kept
/// (at a quarter of the sheet's insets, the mini desktop's scale), its
/// edges and middle stretched.
fn nine_slice(
    canvas: &mut RgbaImage,
    picture: &RgbaImage,
    [top, right, bottom, left]: [u32; 4],
    [x, y, w, h]: [u32; 4],
) {
    let (pw, ph) = picture.dimensions();
    let small = |inset: u32, room: u32| (inset / 4).clamp(1, room / 2);
    let (dt, db, dl, dr) = (small(top, h), small(bottom, h), small(left, w), small(right, w));
    // Each row and column: where it is on the picture, and on the canvas.
    let columns =
        [(0, left, x, dl), (left, pw - left - right, x + dl, w - dl - dr), (pw - right, right, x + w - dr, dr)];
    let rows = [(0, top, y, dt), (top, ph - top - bottom, y + dt, h - dt - db), (ph - bottom, bottom, y + h - db, db)];
    for (sy, sh, dy, dh) in rows {
        for (sx, sw, dx, dw) in columns {
            if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
                continue;
            }
            let cell = image::imageops::crop_imm(picture, sx, sy, sw, sh).to_image();
            let cell = image::imageops::resize(&cell, dw, dh, image::imageops::FilterType::Triangle);
            image::imageops::overlay(canvas, &cell, i64::from(dx), i64::from(dy));
        }
    }
}

/// A 5 × 7 font for the guides' names: capitals and `-`.
fn glyph(letter: char) -> [u8; 7] {
    match letter {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0a],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        '-' => [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
        _ => [0; 7],
    }
}

fn text_width(text: &str, scale: u32) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX).saturating_mul(6 * scale)
}

fn draw_text(sheet: &mut RgbaImage, text: &str, x: u32, y: u32, scale: u32, colour: [u8; 4]) {
    let (width, height) = sheet.dimensions();
    for (index, letter) in (0u32..).zip(text.chars()) {
        let left = x + index * 6 * scale;
        for (row, bits) in (0u32..).zip(glyph(letter)) {
            for column in 0..5u32 {
                if bits & (0x10 >> column) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let (px, py) = (left + column * scale + dx, y + row * scale + dy);
                        if px < width && py < height {
                            sheet.put_pixel(px, py, image::Rgba(colour));
                        }
                    }
                }
            }
        }
    }
}

/// The hue pass between two grounds: a turn of Oklab's (a, b) plane by the
/// difference in hue, and a scale by the chroma ratio, 0 to 2.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    cos: f32,
    sin: f32,
    scale: f32,
}

/// Below this, a colour has no hue to speak of.
const NO_CHROMA: f32 = 1e-4;

impl Turn {
    /// The turn from `made` to `ground`: `None` when they're the same colour,
    /// where the pictures are shown untouched.
    pub fn between(made: Color, ground: Color) -> Option<Turn> {
        if made == ground {
            return None;
        }
        let [_, made_a, made_b] = oklab(made.red(), made.green(), made.blue());
        let [_, a, b] = oklab(ground.red(), ground.green(), ground.blue());
        let made_chroma = made_a.hypot(made_b);
        let chroma = a.hypot(b);
        let scale = if made_chroma < NO_CHROMA {
            if chroma < NO_CHROMA { 1.0 } else { 2.0 }
        } else {
            (chroma / made_chroma).clamp(0.0, 2.0)
        };
        // A grey ground, or one made on grey, has no hue to turn by.
        let turn = if made_chroma < NO_CHROMA || chroma < NO_CHROMA { 0.0 } else { b.atan2(a) - made_b.atan2(made_a) };
        Some(Turn { cos: turn.cos(), sin: turn.sin(), scale })
    }

    /// The colour `rgb` turned.
    pub fn colour(self, [r, g, b]: [u8; 3]) -> [u8; 3] {
        let [lightness, a, b] = oklab(r, g, b);
        let turned_a = self.scale * (a * self.cos - b * self.sin);
        let turned_b = self.scale * (a * self.sin + b * self.cos);
        from_oklab([lightness, turned_a, turned_b])
    }

    /// Every pixel of `rgba` turned, its alpha kept. A colour seen once is
    /// turned once: a sheet repeats its colours a great deal.
    pub fn apply(self, rgba: &mut RgbaImage) {
        let mut seen: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
        for pixel in rgba.pixels_mut() {
            let [r, g, b, alpha] = pixel.0;
            if alpha == 0 {
                continue;
            }
            let [r, g, b] = *seen.entry([r, g, b]).or_insert_with(|| self.colour([r, g, b]));
            pixel.0 = [r, g, b, alpha];
        }
    }
}

fn linear(channel: u8) -> f32 {
    let channel = f32::from(channel) / 255.0;
    if channel <= 0.040_45 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
}

fn encoded(channel: f32) -> u8 {
    let channel = channel.clamp(0.0, 1.0);
    let channel = if channel <= 0.003_130_8 { channel * 12.92 } else { 1.055 * channel.powf(1.0 / 2.4) - 0.055 };
    // Held to 0..=255 first, so the cast is exact.
    (channel * 255.0).round().clamp(0.0, 255.0) as u8
}

/// An sRGB colour as Oklab's (L, a, b), as `Colors.oklch` reads it.
fn oklab(r: u8, g: u8, b: u8) -> [f32; 3] {
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Oklab's (L, a, b) back to sRGB, clamped.
fn from_oklab([lightness, a, b]: [f32; 3]) -> [u8; 3] {
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        encoded(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s),
        encoded(-1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s),
        encoded(-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(colour: Color) -> [u8; 3] {
        [colour.red(), colour.green(), colour.blue()]
    }

    use crate::testing::{FIXTURE_GROUND, FIXTURE_THEME, fixture_sheet, fixture_themes};

    /// The test sheets that are files: `busy.png`, from `make-busy.py`.
    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    #[test]
    fn the_layout_fits_the_sheet_and_only_the_window_areas_overlap() {
        let (width, height) = SHEET;
        let inside = |outer: &Element, inner: &Element| {
            inner.x >= outer.x + outer.insets[3]
                && inner.y >= outer.y + outer.insets[0]
                && inner.x + inner.width <= outer.x + outer.width - outer.insets[1]
                && inner.y + inner.height <= outer.y + outer.height - outer.insets[2]
        };
        let frame = ELEMENTS.iter().find(|element| element.id == "frame").expect("frame");
        for (index, a) in ELEMENTS.iter().enumerate() {
            assert!(a.x + a.width <= width && a.y + a.height <= height, "{} on the sheet", a.id);
            let [top, right, bottom, left] = a.insets;
            assert!(top + bottom < a.height && left + right < a.width, "{}: insets inside", a.id);
            for b in &ELEMENTS[index + 1..] {
                let apart =
                    a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
                let window_area = |e: &Element| ["side-left", "app-ground", "side-right"].contains(&e.id);
                if (a.id == "frame" && window_area(b)) || (b.id == "frame" && window_area(a)) {
                    assert!(inside(frame, if a.id == "frame" { b } else { a }), "{} in the frame's middle", b.id);
                } else {
                    assert!(apart, "{} and {} overlap", a.id, b.id);
                }
            }
        }
        assert!(WINDOW.iter().all(|id| ELEMENTS.iter().any(|element| element.id == *id)));
    }

    #[test]
    fn the_fixture_sheet_has_every_element_and_reads_without_a_wash() {
        let file = fixture_themes().join(format!("{FIXTURE_THEME}.png"));
        let sheet = image::open(&file).expect("fixture.png").into_rgba8();
        assert_eq!(sheet.dimensions(), SHEET, "drawn at the sheet's size");
        let pictures = cut(&sheet, FIXTURE_GROUND, FIXTURE_GROUND);
        for element in ELEMENTS {
            let picture = pictures.get(element.id).unwrap_or_else(|| panic!("{}", element.id));
            assert_eq!(picture.image.size().width, element.width);
            assert_eq!(picture.insets, element.insets);
            if element.text {
                assert!(picture.light, "{}: light ink on dark paper", element.id);
                assert!(!picture.wash, "{}: no wash on plain paper", element.id);
            }
        }
    }

    /// Every pixel of the band, washed or not, under the ink chosen: the
    /// ink's contrast against it, the least of them.
    fn least_contrast(rgba: &RgbaImage, element: &Element, picture: &Picture, under: [u8; 3]) -> f32 {
        let ink = if picture.light { LIGHT_INK } else { DARK_INK };
        let other = if picture.light { DARK_INK } else { LIGHT_INK };
        let (width, height) = rgba.dimensions();
        let [_, right, _, left] = element.insets;
        let alpha = (WASH * 255.0).round() as u8;
        let mut least = f32::MAX;
        for y in height / 5..height - height / 5 {
            for x in left..width - right {
                let mut colour = over(rgba.get_pixel(x, y).0, under);
                if picture.wash {
                    colour = over([other[0], other[1], other[2], alpha], colour);
                }
                least = least.min(contrast(luminance(ink), luminance(colour)));
            }
        }
        least
    }

    /// Readable: on the fixture and on a busy sheet, every element with text
    /// reads at 3:1 or more, either over the band's average with the band
    /// quiet, or, washed, over every pixel of the band.
    #[test]
    fn every_label_reads_on_the_fixture_and_a_busy_sheet() {
        let grounds = [FIXTURE_GROUND, Color::from_rgb_u8(0x00, 0x47, 0xab), Color::from_rgb_u8(0xe8, 0xe4, 0xda)];
        let busy = fixtures().join("busy.png");
        let mut washed = 0;
        for (file, made_with) in [
            (fixture_themes().join(format!("{FIXTURE_THEME}.png")), FIXTURE_GROUND),
            (busy, Color::from_rgb_u8(0x80, 0x40, 0x40)),
        ] {
            let sheet = to_sheet(image::open(&file).expect("the sheet").into_rgba8());
            for ground in grounds {
                let pictures = cut(&sheet, made_with, ground);
                let turn = Turn::between(made_with, ground);
                for element in ELEMENTS.iter().filter(|element| element.text) {
                    let picture = pictures.get(element.id).expect("every element pictured");
                    let mut rgba =
                        image::imageops::crop_imm(&sheet, element.x, element.y, element.width, element.height)
                            .to_image();
                    if let Some(turn) = turn {
                        turn.apply(&mut rgba);
                    }
                    let reading = Reading::of(&rgba, element.insets, rgb(ground));
                    if picture.wash {
                        washed += 1;
                        let least = least_contrast(&rgba, element, picture, rgb(ground));
                        assert!(least >= LEAST_CONTRAST, "{} on {}: {least} washed", element.id, file.display());
                    } else {
                        assert!(reading.contrast >= LEAST_CONTRAST && reading.spread <= BUSY, "{}", element.id);
                    }
                }
            }
        }
        assert!(washed > 0, "the busy sheet is washed somewhere");
    }

    #[test]
    fn the_ink_follows_the_band() {
        let plain =
            |colour: [u8; 3]| RgbaImage::from_pixel(40, 20, image::Rgba([colour[0], colour[1], colour[2], 255]));
        let dark = Reading::of(&plain([0x20, 0x20, 0x20]), [0; 4], [0; 3]);
        assert!(dark.light && !dark.wash && dark.spread < 1e-3);
        let light = Reading::of(&plain([0xf0, 0xf0, 0xe0]), [0; 4], [0; 3]);
        assert!(!light.light && !light.wash);
        // Black and white stripes: busy, washed.
        let stripes = RgbaImage::from_fn(40, 20, |x, _| image::Rgba(if x % 4 < 2 { [0, 0, 0, 255] } else { [255; 4] }));
        let busy = Reading::of(&stripes, [0; 4], [0; 3]);
        assert!(busy.wash && busy.spread > BUSY);
        // Only the band counts: stripes in the top and bottom fifths, and
        // the insets, leave it plain.
        let framed = RgbaImage::from_fn(40, 20, |x, y| {
            if !(4..16).contains(&y) || !(6..34).contains(&x) {
                image::Rgba([255; 4])
            } else {
                image::Rgba([0x20, 0x20, 0x20, 255])
            }
        });
        assert!(!Reading::of(&framed, [0, 6, 0, 6], [0; 3]).wash);
    }

    /// Settings' ON and OFF in the VM: a band light enough that the light
    /// ink read on its average, crossed by bright streaks too thin to make
    /// it busy. Judged by its worst spots it takes the dark ink (or a wash),
    /// and every pixel, the streaks too, reads at 3:1 under it.
    #[test]
    fn a_light_band_with_bright_streaks_gets_a_contrasting_ink_or_a_wash() {
        // A 50 × 20 band of #707070 crossed by one 1px streak of #f0f0f0:
        // 2% of the band.
        let streaky = RgbaImage::from_fn(50, 20, |x, _| {
            image::Rgba(if x == 25 { [0xf0, 0xf0, 0xf0, 255] } else { [0x70, 0x70, 0x70, 255] })
        });
        let reading = Reading::of(&streaky, [0; 4], [0; 3]);
        assert!(reading.spread <= BUSY, "too few streaks to be busy: {}", reading.spread);
        // By the average alone, the light ink would have been chosen,
        // unwashed: the case seen.
        let mean = (luminance([0x70; 3]) * 49.0 + luminance([0xf0; 3])) / 50.0;
        assert!(contrast(luminance(LIGHT_INK), mean) > contrast(luminance(DARK_INK), mean));
        assert!(contrast(luminance(LIGHT_INK), mean) >= LEAST_CONTRAST);
        // Now: the light ink on the streak is under 3:1, so it isn't
        // the one left unwashed.
        assert!(contrast(luminance(LIGHT_INK), luminance([0xf0; 3])) < LEAST_CONTRAST);
        assert!(reading.wash || !reading.light, "{reading:?}");
        let element = Element { id: "streaky", x: 0, y: 0, width: 50, height: 20, insets: [0; 4], text: true };
        let picture = Picture { image: Image::default(), insets: [0; 4], light: reading.light, wash: reading.wash };
        let least = least_contrast(&streaky, &element, &picture, [0; 3]);
        assert!(least >= LEAST_CONTRAST, "{least} under {reading:?}");
    }

    #[test]
    fn a_sheet_of_another_size_is_scaled_and_a_clear_element_is_none() {
        let small = RgbaImage::from_pixel(960, 600, image::Rgba([0x30, 0x30, 0x30, 255]));
        assert_eq!(to_sheet(small).dimensions(), SHEET);
        let mut sheet = RgbaImage::new(SHEET.0, SHEET.1);
        let button = ELEMENTS.iter().find(|element| element.id == "button").expect("button");
        for y in button.y..button.y + button.height {
            for x in button.x..button.x + button.width {
                sheet.put_pixel(x, y, image::Rgba([0xf0, 0xf0, 0xf0, 255]));
            }
        }
        let pictures = cut(&sheet, crate::theme::GREY, crate::theme::GREY);
        assert!(pictures.get("frame").is_none(), "a clear element is no picture");
        assert!(!pictures.get("button").expect("the button").light, "dark ink on white");
    }

    /// [485]: a button made in Z on Paper with its corners erased keeps
    /// them clear through the cut and the tint, so `ZNineSlice` draws a
    /// rounded button over what's behind it, no box around it.
    #[test]
    fn an_erased_corner_stays_clear_through_the_cut_and_the_tint() {
        let button = ELEMENTS.iter().find(|element| element.id == "button").expect("button");
        let mut sheet = RgbaImage::from_pixel(SHEET.0, SHEET.1, image::Rgba([0xf2, 0xf0, 0xeb, 255]));
        sheet.put_pixel(button.x, button.y, image::Rgba([0; 4]));
        sheet.put_pixel(button.x + 1, button.y, image::Rgba([0xf2, 0xf0, 0xeb, 100]));
        let made = Color::from_rgb_u8(0x8a, 0x3b, 0x2e);
        for ground in [made, Color::from_rgb_u8(0x00, 0x47, 0xab)] {
            let pictures = cut(&sheet, made, ground);
            let image = pictures.get("button").expect("the button").image.to_rgba8().expect("rgba");
            let alpha = |x: usize| image.as_slice()[x].a;
            assert_eq!((alpha(0), alpha(1), alpha(2)), (0, 100, 255), "tinted: {}", ground != made);
        }
    }

    /// [488]: a thumbnail is a mini desktop drawn from the sheet as made:
    /// the sheet's paper over the ground where the window stands, the bare
    /// ground where the sheet is clear. [489]: with the Tint on, tinted
    /// for the ground as the windows draw it.
    #[test]
    fn a_thumbnail_is_a_mini_desktop_from_the_sheet_tinted_only_with_its_tint_on() {
        let sheet = fixture_sheet();
        let ground = [0x00, 0x47, 0xab];
        let thumb = thumbnail(&sheet, ground, None);
        assert_eq!(thumb.dimensions(), THUMBNAIL);
        // The middle of the app's ground: the fixture's paper, not the ground.
        let paper = thumb.get_pixel(48, 34).0;
        assert_eq!(&paper[..3], &[0x26, 0x1f, 0x19], "as made");
        // Beside the window, above the taskbar: the ground alone.
        assert_eq!(&thumb.get_pixel(100, 30).0[..3], &ground);
        // Tint on: the paper turned toward the blue ground's hue.
        let tinted = thumbnail(&sheet, ground, Some(rgb(FIXTURE_GROUND)));
        let [r, _, b, _] = tinted.get_pixel(48, 34).0;
        assert!(b > r, "turned blue: {:?}", tinted.get_pixel(48, 34).0);
        assert_eq!(&tinted.get_pixel(100, 30).0[..3], &ground, "the ground itself untouched");
        // Recorded on this very ground: as made.
        assert_eq!(thumbnail(&sheet, ground, Some(ground)), thumb);
        // A clear sheet: the ground everywhere.
        let clear = thumbnail(&RgbaImage::new(SHEET.0, SHEET.1), ground, None);
        assert!(clear.pixels().all(|pixel| pixel.0 == [0x00, 0x47, 0xab, 255]));
    }

    #[test]
    fn the_guides_outline_every_element() {
        let guides = guides();
        assert_eq!(guides.dimensions(), SHEET);
        for element in ELEMENTS {
            assert_ne!(guides.get_pixel(element.x, element.y).0[3], 0, "{}'s corner", element.id);
        }
        assert_eq!(guides.get_pixel(SHEET.0 - 1, 600).0[3], 0, "clear between them");
        // Every name stays inside its own rectangle: nothing between them.
        let inside = |x: u32, y: u32| {
            ELEMENTS.iter().any(|e| (e.x..e.x + e.width).contains(&x) && (e.y..e.y + e.height).contains(&y))
        };
        assert!(guides.enumerate_pixels().all(|(x, y, pixel)| pixel.0[3] == 0 || inside(x, y)));
    }

    #[test]
    fn themes_are_pngs_and_the_first_folder_wins() {
        let dir = std::env::temp_dir().join(format!("zyme-app-custom-folders-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (user, system) = (dir.join("user"), dir.join("system"));
        fs::create_dir_all(&user).expect("scratch");
        fs::create_dir_all(&system).expect("scratch");
        for file in [user.join("paper.png"), system.join("paper.png"), system.join("ink.png"), user.join("notes.txt")] {
            fs::write(&file, b"x").expect("write");
        }
        fs::write(user.join(".hidden.png"), b"x").expect("write");
        let folders = [user.clone(), system];
        assert_eq!(installed_in(&folders), ["ink", "paper"]);
        assert_eq!(find_in(&folders, "paper"), Some(user.join("paper.png")));
        assert!(find_in(&folders, "../system/ink").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_made_with_ground_leaves_the_pictures_untouched() {
        assert_eq!(Turn::between(FIXTURE_GROUND, FIXTURE_GROUND), None);
    }

    #[test]
    fn the_hue_turns_by_the_grounds_difference() {
        let made = Color::from_rgb_u8(0x8a, 0x3b, 0x2e);
        let blue = Color::from_rgb_u8(0x00, 0x47, 0xab);
        let turn = Turn::between(made, blue).expect("different grounds");
        // The made-with ground itself takes the new ground's hue and chroma.
        let [r, g, b] = turn.colour(rgb(made));
        let [_, turned_a, turned_b] = oklab(r, g, b);
        let [_, blue_a, blue_b] = oklab(blue.red(), blue.green(), blue.blue());
        assert!((turned_a - blue_a).abs() < 0.02 && (turned_b - blue_b).abs() < 0.02, "{r} {g} {b}");
        // A grey keeps its grey: no chroma to turn.
        assert_eq!(turn.colour([0x80, 0x80, 0x80]), [0x80, 0x80, 0x80]);
    }

    #[test]
    fn a_grey_ground_greys_the_pictures_and_the_ratio_is_held_to_two() {
        let made = Color::from_rgb_u8(0x8a, 0x3b, 0x2e);
        let grey = Color::from_rgb_u8(0x1a, 0x1a, 0x1a);
        let turn = Turn::between(made, grey).expect("different grounds");
        let [r, g, b] = turn.colour([0xc0, 0x60, 0x30]);
        assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "greyed: {r} {g} {b}");
        let vivid = Turn::between(Color::from_rgb_u8(0x30, 0x2e, 0x2c), Color::from_rgb_u8(0xff, 0x00, 0x00))
            .expect("different grounds");
        assert!((vivid.scale - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_settings_name_the_theme_and_its_ground() {
        let dir = std::env::temp_dir().join(format!("zyme-app-custom-theme-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("settings.json");
        let read = |json: &str| {
            fs::write(&file, json).expect("write");
            (stored_name(&file), wanted(&file))
        };
        fixture_themes();
        assert_eq!(read(r#"{"theme": {"look": "tight-bevel", "custom": "paper"}}"#), (Some("paper".to_owned()), None));
        let blue = Color::from_rgb_u8(0x00, 0x47, 0xab);
        let name = FIXTURE_THEME.to_owned();
        assert_eq!(
            read(r##"{"theme": {"look": "custom", "custom": "fixture", "ground": "#0047ab"}}"##).1,
            Some(Wanted { name: name.clone(), made_with: blue, ground: blue }),
            "nothing recorded: shown as it is"
        );
        assert_eq!(
            read(
                r##"{"theme": {"look": "custom", "custom": "fixture", "ground": "#0047ab",
                    "custom_made_with": {"fixture": "#2b241c"}}}"##
            )
            .1,
            Some(Wanted { name, made_with: FIXTURE_GROUND, ground: blue })
        );
        // [489]: no theme named, a name that isn't plain, or one not
        // installed: nothing stands in, and the look is Original ([490]).
        for json in [
            r#"{"theme": {"look": "custom"}}"#,
            r#"{"theme": {"look": "custom", "custom": "../etc"}}"#,
            r#"{"theme": {"look": "custom", "custom": "nowhere"}}"#,
        ] {
            assert_eq!(read(json).1, None, "{json}");
            assert_eq!(crate::look::stored(&file), Look::Original, "{json}");
        }
        assert_eq!(read(r#"{"theme": {"look": "custom", "custom": "../etc"}}"#).0, None);
        assert!(find("../etc").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
