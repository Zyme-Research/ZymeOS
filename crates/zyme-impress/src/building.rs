//! The building ([279]): five minutes of making one picture from the five
//! dealt, on Z's canvas (`zyme-canvas`, as Z uses it), with no Slint here so
//! the tool set is tested without a display.
//!
//! *Only the five pictures can reach the canvas.* The canvas has two tools,
//! Move (move, resize, turn and distort, as Z's) and Erase; nothing else is
//! in its tool set, so no other brush can be taken up. Layers come only from
//! [`Building::layer_of`], by the picture's place in the deal; the window
//! takes no drops, has no paste, no import and no files. Undo and redo,
//! the layer order and deleting a layer are the canvas's own, unchanged.
//!
//! The canvas is one fixed square, [`SIDE`] a side, for everyone: the
//! pictures are compared side by side in the showing ([280]).

use image::RgbaImage;
use zyme_canvas::keys::{self, CanvasKey, KeyPress};
use zyme_canvas::piece::{self, Dropped};
use zyme_canvas::{Canvas, Cap, Kind};
use zyme_impress::deal::Picture;

/// The canvas's side, in pixels: every player's canvas is this square.
/// 2000 is Z's default canvas's long side (1600 × 2000), so a dealt
/// picture lands at the size it would in Z, and a flattened hand-in stays
/// a few megabytes.
pub const SIDE: u32 = 2000;

/// The thumbnail's longer side in the strip, in pixels: twice its size on
/// screen, so it stays sharp at a scale of 2.
pub const THUMB: u32 = 128;

/// The last stretch of the clock, shown in the alarm hue.
pub const ALARM_SECS: u64 = 30;

/// The tools, the same for everyone: a cut-down Z.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Moves the current layer; its handles resize it, just outside a
    /// corner turns it, Mod on a corner distorts it (Z's Move).
    Move,
    /// Erases the current layer's pixels (Z's Erase).
    Erase,
}

impl zyme_canvas::Tool for Tool {
    fn kind(self) -> Kind {
        match self {
            Tool::Move => Kind::Move,
            Tool::Erase => Kind::Erase,
        }
    }
}

/// The tool set, Move in hand first.
pub const TOOLS: [Tool; 2] = [Tool::Move, Tool::Erase];

impl Tool {
    /// Its place on the tool bar, which the window's buttons name.
    pub fn index(self) -> i32 {
        match self {
            Tool::Move => 0,
            Tool::Erase => 1,
        }
    }

    pub fn from_index(index: i32) -> Option<Tool> {
        usize::try_from(index).ok().and_then(|index| TOOLS.get(index).copied())
    }

    /// Its key, Z's: V for Move, E for Erase.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Move => "V",
            Tool::Erase => "E",
        }
    }
}

/// The canvas a round is built on: Z's switches for what the cut-down set
/// keeps (undo, Move's turn and distort, its double-click pick, kept poses),
/// none of the rest (no adjustment layers, no mirror, no selections).
pub fn canvas() -> Canvas<Tool> {
    let mut canvas = Canvas::new(&TOOLS, zyme_canvas::Unlimited, (SIDE, SIDE)).with_undo(Cap::DEFAULT);
    canvas.transforms = true;
    canvas.picks = true;
    canvas
}

/// One of the five pictures, read once at the deal: fitted to land as Z
/// lands a picture (65% of the canvas at most), and its thumbnail for the
/// strip. `None` for a picture that couldn't be read.
pub struct Dealt {
    pub name: String,
    pub pixels: Option<RgbaImage>,
    pub thumb: Option<RgbaImage>,
}

impl Dealt {
    fn read(picture: &Picture) -> Dealt {
        let read = image::load_from_memory(&picture.bytes).ok().map(|image| image.into_rgba8());
        let thumb = read.as_ref().map(|pixels| thumbnail(pixels, THUMB));
        Dealt { name: picture.name.clone(), pixels: read.map(|pixels| piece::fit(pixels, (SIDE, SIDE))), thumb }
    }
}

/// `pixels` shrunk to `long` on its longer side, its shape kept (the
/// strip's, and the results' [280]).
pub fn thumbnail(pixels: &RgbaImage, long: u32) -> RgbaImage {
    let (w, h) = pixels.dimensions();
    let longest = w.max(h).max(1) as f32;
    let side = |v: u32| ((v as f32 * long as f32 / longest).round() as u32).clamp(1, long);
    image::imageops::thumbnail(pixels, side(w), side(h))
}

/// This round's building: the pictures dealt, and whether yours is in.
pub struct Building {
    pub round: u32,
    pub pictures: Vec<Dealt>,
    /// Handed in, on Done or at time's up: the canvas is shut.
    pub handed_in: bool,
}

impl Building {
    pub fn new(round: u32, pictures: &[Picture]) -> Building {
        Building { round, pictures: pictures.iter().map(Dealt::read).collect(), handed_in: false }
    }

    /// The picture at `index` in the deal, as a layer ready to land: the
    /// one way anything reaches the canvas. `None` past the deal, or for a
    /// picture that couldn't be read.
    pub fn layer_of(&self, index: usize) -> Option<Dropped> {
        let dealt = self.pictures.get(index)?;
        let pixels = dealt.pixels.clone()?;
        let name = std::path::Path::new(&dealt.name)
            .file_stem()
            .map_or_else(|| dealt.name.clone(), |stem| stem.to_string_lossy().into_owned());
        // The lineage a layer keeps (`derived_from`): the dealt file's name.
        Some(Dropped { name, pixels, derived_from: dealt.name.clone() })
    }
}

/// What a key does on the building screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// The canvas's own: Esc, the brush's size, undo and redo, the layer
    /// order, the hand and fit.
    Canvas(CanvasKey),
    Tool(Tool),
    /// Delete or Backspace: delete the selected layers.
    Delete,
}

/// What the dispatcher is told about the window.
pub struct Context {
    /// A press is under way.
    pub pressing: bool,
    /// The tool in hand is a brush (Erase): `[` and `]` size it.
    pub brush: bool,
}

/// Z's keys, as many as the tool set keeps: Esc and `[ ]` for the gesture,
/// then Mod + Z and Mod + Shift + Z, Mod + `[ ]` (with Shift, to the
/// bottom and top), V and E, Delete or Backspace for the layer, Space and
/// Ctrl/Cmd for the hand, `0` to fit. A text field never gets here.
pub fn dispatch(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::dispatch(press, context, &[gesture, window])
}

fn gesture(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::gesture(press, context.pressing, context.brush).map(Action::Canvas)
}

fn window(press: &KeyPress, _: &Context) -> Option<Action> {
    if let Some(key) = keys::history(press).or_else(|| keys::arrange(press)) {
        return Some(Action::Canvas(key));
    }
    use slint::platform::Key;
    if (press.is(Key::Delete) || press.is(Key::Backspace)) && !press.command {
        return Some(Action::Delete);
    }
    if !press.command && !press.shift {
        for tool in TOOLS {
            if press.text.eq_ignore_ascii_case(tool.key()) {
                return Some(Action::Tool(tool));
            }
        }
    }
    keys::navigation(press).map(Action::Canvas)
}

/// The time left as the clock shows it, `m:ss`, rounded up: it reads 0:00
/// only when the host says time's up.
pub fn clock(left: std::time::Duration) -> String {
    let secs = left.as_millis().div_ceil(1000) as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use zyme_canvas::Tool as _;
    use zyme_impress::wire::Blob;

    fn png(width: u32, height: u32) -> Blob {
        let pixels = RgbaImage::from_pixel(width, height, image::Rgba([200, 40, 40, 255]));
        Blob::from(zyme_canvas::export::encode(&pixels).expect("png"))
    }

    fn press(text: &str, command: bool, shift: bool) -> KeyPress {
        KeyPress { text: text.to_owned(), command, shift, ..KeyPress::default() }
    }

    #[test]
    fn the_tool_set_is_move_and_erase_only() {
        let kinds: Vec<Kind> = TOOLS.iter().map(|tool| tool.kind()).collect();
        assert_eq!(kinds, [Kind::Move, Kind::Erase]);
        let canvas = canvas();
        assert_eq!(canvas.piece.size(), (SIDE, SIDE), "one square for everyone");
        assert_eq!(canvas.tool(), Tool::Move);
        assert!(!canvas.adjustments && !canvas.confined, "no adjustment layers");
    }

    #[test]
    fn only_the_dealt_pictures_become_layers() {
        let pictures: Vec<Picture> = (0..5)
            .map(|n| Picture { name: format!("p{n}.png"), bytes: png(400 + n * 10, 300) })
            .chain([Picture { name: "broken.png".to_owned(), bytes: Blob::from(&b"not a picture"[..]) }])
            .collect();
        let building = Building::new(1, &pictures);
        let dropped = building.layer_of(2).expect("a dealt picture");
        assert_eq!((dropped.name.as_str(), dropped.derived_from.as_str()), ("p2", "p2.png"));
        // Fitted as Z lands a picture: 65% of the canvas on its longer side.
        assert_eq!(dropped.pixels.width(), (SIDE as f32 * 0.65).round() as u32);
        assert!(building.layer_of(5).is_none(), "a picture that can't be read lands nothing");
        assert!(building.layer_of(6).is_none(), "nothing past the deal");
        assert!(building.pictures[0].thumb.as_ref().is_some_and(|t| t.width() == THUMB));
    }

    #[test]
    fn the_keys_are_z_s_cut_down() {
        let context = Context { pressing: false, brush: false };
        let at = |text, command, shift| dispatch(&press(text, command, shift), &context);
        assert_eq!(at("z", true, false), Some(Action::Canvas(CanvasKey::Undo)));
        assert_eq!(at("Z", true, true), Some(Action::Canvas(CanvasKey::Redo)));
        assert_eq!(at("]", true, false), Some(Action::Canvas(CanvasKey::Arrange(zyme_canvas::Arrange::Up))));
        assert_eq!(at("e", false, false), Some(Action::Tool(Tool::Erase)));
        assert_eq!(at("v", false, false), Some(Action::Tool(Tool::Move)));
        assert_eq!(at("\u{7f}", false, false), Some(Action::Delete));
        assert_eq!(at("0", false, false), Some(Action::Canvas(CanvasKey::Fit)));
        // No paste, no import, no open, no save, no selection, no other brush.
        for (text, command) in
            [("v", true), ("i", true), ("o", true), ("s", true), ("a", true), ("b", false), ("j", true)]
        {
            assert_eq!(at(text, command, false), None, "{text} with Mod {command}");
        }
        let erasing = Context { pressing: false, brush: true };
        assert_eq!(dispatch(&press("]", false, false), &erasing), Some(Action::Canvas(CanvasKey::Size(5.0))));
    }

    #[test]
    fn the_clock_rounds_up() {
        assert_eq!(clock(Duration::from_secs(300)), "5:00");
        assert_eq!(clock(Duration::from_millis(29_001)), "0:30");
        assert_eq!(clock(Duration::from_millis(1)), "0:01");
        assert_eq!(clock(Duration::ZERO), "0:00");
    }
}
