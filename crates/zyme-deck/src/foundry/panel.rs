//! The panel (Zyme Draw's `panelArt.js`, `card_maker.md` §3.5): the
//! picture under the plate's window. Twelve are dealt from the panel-art
//! folder, a folder of card imagery kept apart from the main pool, or,
//! while none is chosen, from the input and output folders together (the
//! deck's own finished pieces feeding its faces). One is placed under the
//! plate, fitted whole inside the face, and arranged with the standing
//! mask brush (Arrange, Erase, Restore, as a placement's), the plate's
//! alpha cropping it live. Until the Press it can be put back and another
//! taken from the same twelve.

use std::ops::Range;
use std::path::{Path, PathBuf};

use image::{GrayImage, Luma, RgbaImage, imageops};
use zyme_canvas::Kind;
use zyme_format::{Layer, Mask};
use zyme_io::settings::{self, Value};

use crate::card::graft::{MaskModes, Mode, SOFTEN};
use crate::card::reveal::Brush;
use crate::card::{Canvas, Card, Control, Ctx, Input, Pick, Picture, Reply, reopen, take_doc};
use crate::deck::Session;

/// The key in Deck's settings file under which Foundry keeps its folders.
pub(super) const SETTINGS: &str = "foundry";

/// The key under it that names the panel-art folder.
const FOLDER: &str = "panel_art";

/// The panel grid's words (`uiText.json`'s `foundry.panel`).
pub const TITLE: &str = "THE PANEL";
pub const GRID_HINT: &str = "Take an image for the window, a hand dealt from your panel-art pool. It lands under the plate; the window crops it.";
pub const GRID_CONFIRM: &str = "Choose card image";
pub const PICK_HINT: &str = "Take an image from the grid. It lands under the plate, and the window crops it.";
pub const REDEAL: &str = "Re-deal the images";
pub const ART_FROM: &str = "Panel art from";
pub const ART_FROM_FALLBACK: &str = "Panel art from the input + export folders. Point it at a dedicated folder to curate the card imagery apart from the main pool.";
pub const CHOOSE_FOLDER: &str = "Choose panel art folder…";
pub const REPICK: &str = "Put it back and re-pick";
pub const MOUNTING: &str = "Mounting the plate…";
pub const PLACING: &str = "Placing the art…";

/// The sentence before and after the mask brush's own, while the picture
/// is in hand (`arrangeHint` and `liveUntilPress`).
const ARRANGE_INTRO: &str = "Arrange the art under the window. The plate's edge crops whatever crosses it.";
const LIVE: &str = "Everything stays live until the Press.";
/// What the panel says while arranging (`deckPanel.arrangeHint`).
const ARRANGE: &str = "Drag to move, corner handles to scale, top handle to rotate.";

/// Where the panel's pictures come from, as Zyme Draw's `fetchArtSources`
/// finds them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sources {
    pub files: Vec<PathBuf>,
    /// The panel-art folder they came from, when one is chosen and holds
    /// pictures; none while they're the input and output folders'.
    pub folder: Option<PathBuf>,
    /// Why there are none.
    pub error: Option<String>,
}

/// The pictures the panel may deal: the panel-art folder's, if it's set
/// and holds any; else the input folder's (`skip` the subfolders other
/// apps write into) and the output folder's together. With none, the
/// first error met, else Zyme Draw's "No images to offer.".
pub fn sources(panel_art: Option<&Path>, input: Option<&Path>, output: Option<&Path>, skip: &[PathBuf]) -> Sources {
    let mut errors = Vec::new();
    let mut list = |folder: &Path, skip: &[PathBuf], what: &str| match zyme_io::images(folder, skip) {
        Ok(files) => files,
        Err(e) => {
            errors.push(format!("Cannot read {what} folder: {e}"));
            Vec::new()
        }
    };
    if let Some(folder) = panel_art {
        let files = list(folder, &[], "panel art");
        if !files.is_empty() {
            return Sources { files, folder: Some(folder.to_path_buf()), error: None };
        }
    }
    let mut files = input.map(|folder| list(folder, skip, "input")).unwrap_or_default();
    // The output folder is the deck's own: nothing in it is skipped.
    files.extend(output.map(|folder| list(folder, &[], "output")).unwrap_or_default());
    files.dedup();
    let error = files.is_empty().then(|| errors.into_iter().next().unwrap_or_else(|| "No images to offer.".to_owned()));
    Sources { files, folder: None, error }
}

/// `count` of `files`, shuffled together, as `dealPanelGrid` deals them:
/// Fisher–Yates on a copy, the first `count`.
pub fn deal(files: &[PathBuf], count: usize, dice: &mut fastrand::Rng) -> Vec<PathBuf> {
    let mut pool = files.to_vec();
    for i in (1..pool.len()).rev() {
        let j = dice.usize(..=i);
        pool.swap(i, j);
    }
    pool.truncate(count);
    pool
}

/// The panel-art folder Deck's settings file names, if it does.
pub fn folder(settings: Option<&Path>) -> Option<PathBuf> {
    let stored = settings.and_then(settings::read)?;
    stored.get(SETTINGS)?.get(FOLDER)?.as_str().map(PathBuf::from)
}

/// A panel-art folder chosen: kept under `foundry`, beside the rest.
pub fn choose(settings: Option<&Path>, folder: &Path) {
    store(settings, FOLDER, Value::from(folder.display().to_string()));
}

/// `key` set to `value` under the settings file's `foundry`, keeping what
/// else is there.
pub(super) fn store(settings: Option<&Path>, key: &str, value: Value) {
    let Some(file) = settings else { return };
    let mut foundry = settings::read(file)
        .and_then(|stored| stored.get(SETTINGS).filter(|kept| kept.is_object()).cloned())
        .unwrap_or_else(|| Value::Object(Default::default()));
    if let Some(object) = foundry.as_object_mut() {
        object.insert(key.to_owned(), value);
    }
    if let Err(e) = settings::store(file, SETTINGS, Some(foundry)) {
        eprintln!("zyme-deck: couldn't keep Foundry's folders in {}: {e}", file.display());
    }
}

/// A picture fitted whole inside `size` (`mountPanelArt`'s contain:
/// `min(W / w, H / h)`), larger or smaller, its proportions kept.
pub fn contain(pixels: RgbaImage, (width, height): (u32, u32)) -> RgbaImage {
    let (w, h) = (pixels.width().max(1) as f32, pixels.height().max(1) as f32);
    let scale = (width as f32 / w).min(height as f32 / h);
    let to = |side: f32| ((side * scale).round() as u32).max(1);
    let (to_width, to_height) = (to(w), to(h));
    if (to_width, to_height) == pixels.dimensions() {
        return pixels;
    }
    imageops::resize(&pixels, to_width, to_height, imageops::FilterType::CatmullRom)
}

/// The picture under the window, in hand at the panel pick: dealt its
/// grid of twelve, placed just under the plate, centred, with a white
/// mask, and worked with the standing mask brush (`createMaskSession`,
/// opening on Arrange at 40 px, Soft, half softness, full strength, as
/// `FoundryEditor.jsx` resets it for each picture placed). Undo and redo
/// are the canvas's history: Move's drags and turns, and the mask's
/// strokes.
pub struct Art {
    modes: MaskModes,
    brush: Brush,
    /// The layer it was placed at, once placed: under the plate.
    at: Option<usize>,
}

impl Default for Art {
    fn default() -> Self {
        Art::new()
    }
}

impl Art {
    pub fn new() -> Art {
        Art { modes: MaskModes::arranging(), brush: Brush::new(Kind::Brush), at: None }
    }

    /// The panel's words while it's in hand: the art's arrangement, the
    /// brush's or Arrange's sentence, and that everything stays live.
    fn hint(&self) -> String {
        let mode = match self.modes.mode() {
            Mode::Arrange => ARRANGE.to_owned(),
            Mode::Erase => "Paint over the art to erase it.".to_owned(),
            Mode::Restore => "Paint to bring erased areas of the art back.".to_owned(),
            Mode::Soften => SOFTEN.to_owned(),
        };
        format!("{ARRANGE_INTRO} {mode} {LIVE}")
    }
}

impl Card for Art {
    fn pick(&self) -> Option<Pick> {
        Some(Pick { count: super::PANEL_GRID, title: TITLE, hint: GRID_HINT, confirm: GRID_CONFIRM })
    }

    fn waiting(&self) -> &'static str {
        PLACING
    }

    /// The picture goes in just under the topmost layer, the plate, so the
    /// plate's window crops it.
    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, _note: Option<String>) {
        let mut doc = take_doc(ctx.canvas);
        let at = doc.layers.len().saturating_sub(1);
        self.at = None;
        if let Some(picture) = pictures.into_iter().next() {
            let (width, height) = picture.pixels.dimensions();
            let mut layer = Layer::new(picture.name, picture.pixels);
            layer.props.x = (doc.width as i32 - width as i32) / 2;
            layer.props.y = (doc.height as i32 - height as i32) / 2;
            layer.props.derived_from = Some(picture.derived_from);
            layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([255])), 0));
            doc.layers.insert(at, layer);
            self.at = Some(at);
        }
        reopen(ctx.canvas, doc);
        if let Some(at) = self.at {
            ctx.canvas.piece.choose(at);
        }
        self.brush = Brush::open(Kind::Brush, ctx.canvas);
        self.modes.open(ctx.canvas);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        if self.brush.update(ctx.canvas, input) {
            return Reply::Changed;
        }
        self.modes.update(ctx.canvas, input).unwrap_or(Reply::Nothing)
    }

    /// Put back: the picture's layer taken out, the plate and the ground
    /// as they were.
    fn cleanup(&mut self, ctx: Ctx) {
        let Some(at) = self.at.take() else { return };
        let mut doc = take_doc(ctx.canvas);
        if at < doc.layers.len() {
            doc.layers.remove(at);
        }
        reopen(ctx.canvas, doc);
    }

    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint()), self.modes.row()];
        if self.modes.mode() != Mode::Arrange {
            rows.extend(self.brush.rows(canvas));
        }
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(self.modes.tool())
    }

    fn placed(&self, canvas: &Canvas) -> Range<usize> {
        match self.at {
            Some(at) if at < canvas.piece.doc.layers.len() => at..at + 1,
            _ => 0..0,
        }
    }
}
