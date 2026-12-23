//! The building ([279]): five minutes of making one picture from the five
//! dealt, on Z's canvas (`zyme-canvas`), with no Slint here so it's tested
//! without a display. Which tools the canvas has is the round's toolset
//! ([290], `bench`): this module is what every toolset shares, the deal as
//! pictures to place, the keys and the clock.
//!
//! *Only the five pictures can reach the canvas.* Layers come only from
//! [`Building::layer_of`], by the picture's place in the deal; the window
//! takes no drops, has no paste, no import and no files, in any toolset.
//!
//! The canvas is one fixed size for everyone, the shape the host chose
//! ([508], [`Shape`]: landscape 4:3, portrait 4:3 or square, the long side
//! 2000 px): the pictures are compared side by side in the showing ([280]).

use image::RgbaImage;
use zyme_canvas::keys::{self, CanvasKey, KeyPress};
use zyme_canvas::piece::{self, Dropped};
use zyme_canvas::{Arrange, Kind, Merge, SelectKey, tools};
use zyme_impress::deal::Picture;
use zyme_impress::wire::{Shape, Toolset};

use crate::bench;

/// The thumbnail's longer side in the strip, in pixels: twice its size on
/// screen, so it stays sharp at a scale of 2.
pub const THUMB: u32 = 128;

/// The last stretch of the clock, shown in the alarm hue.
pub const ALARM_SECS: u64 = 30;

/// One of the five pictures, read once at the deal: fitted to land as Z
/// lands a picture (65% of the canvas at most), and its thumbnail for the
/// strip. `None` for a picture that couldn't be read.
pub struct Dealt {
    pub name: String,
    pub pixels: Option<RgbaImage>,
    pub thumb: Option<RgbaImage>,
}

impl Dealt {
    fn read(picture: &Picture, canvas: Shape) -> Dealt {
        let read = image::load_from_memory(&picture.bytes).ok().map(|image| image.into_rgba8());
        let thumb = read.as_ref().map(|pixels| thumbnail(pixels, THUMB));
        Dealt { name: picture.name.clone(), pixels: read.map(|pixels| piece::fit(pixels, canvas.size())), thumb }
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
    /// The pictures read for a canvas of `canvas`'s shape.
    pub fn new(round: u32, pictures: &[Picture], canvas: Shape) -> Building {
        let pictures = pictures.iter().map(|picture| Dealt::read(picture, canvas)).collect();
        Building { round, pictures, handed_in: false }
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
    /// The canvas's own, which every toolset has: Esc out of a drag, the
    /// brush's size, the hand and fit, an outline closed or an anchor
    /// taken off, a shape placed.
    Canvas(CanvasKey),
    /// A command by its id (`bench`), which the round's toolset has.
    Command(&'static str),
    /// F10: the menu bar, opened from the keyboard.
    Menus,
    /// Esc during a layer row's drag: it lands nowhere.
    CancelDrag,
}

/// What the dispatcher is told about the window.
#[derive(Debug, Clone, Copy)]
pub struct Context {
    pub toolset: Toolset,
    /// A press is under way.
    pub pressing: bool,
    /// The tool in hand has a size (a brush, or Quick): `[` and `]` size it.
    pub sized: bool,
    /// A polygon or magnetic lasso is being clicked: Enter closes it, and
    /// (`anchoring`) Backspace takes its last anchor off.
    pub tracing: bool,
    pub anchoring: bool,
    /// A shape is placed: Enter selects it.
    pub placed: bool,
    /// Something is selected: Delete clears it.
    pub selected: bool,
    /// The brushes paint a mask: X and D are the Brush's greys.
    pub on_mask: bool,
    /// Promise's effect sheet is open: Enter applies it, Esc cancels it,
    /// and it takes every other key.
    pub sheet: bool,
    /// A layer row is being dragged: Esc cancels it.
    pub dragging: bool,
    /// Promise's ADJUST strip is held: Esc backs out of the push.
    pub pushing: bool,
}

#[cfg(test)]
impl Context {
    /// With nothing going on, in `toolset`.
    pub fn at_rest(toolset: Toolset) -> Context {
        Context {
            toolset,
            pressing: false,
            sized: false,
            tracing: false,
            anchoring: false,
            placed: false,
            selected: false,
            on_mask: false,
            sheet: false,
            dragging: false,
            pushing: false,
        }
    }
}

/// Z's keys and Promise's, as many as the round's toolset has commands for:
/// a key whose command the toolset hasn't does nothing here, and falls
/// through. A text field never gets here.
pub fn dispatch(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::dispatch(press, context, &[panel, gesture, window]).filter(|action| match action {
        Action::Command(id) => bench::has(context.toolset, id),
        Action::Canvas(_) | Action::Menus | Action::CancelDrag => true,
    })
}

/// A layer row's drag, Promise's sheet and its ADJUST push, which come
/// first.
fn panel(press: &KeyPress, context: &Context) -> Option<Action> {
    use slint::platform::Key;
    let escape = press.is(Key::Escape);
    if context.dragging && escape {
        return Some(Action::CancelDrag);
    }
    if context.sheet {
        return Some(if escape {
            Action::Command("effect.cancel")
        } else if press.is(Key::Return) {
            Action::Command("effect.apply")
        } else {
            Action::Canvas(CanvasKey::Swallow)
        });
    }
    (context.pushing && escape).then_some(Action::Command("adjust.back-out"))
}

/// The tool in hand: the canvas's Esc and size keys, Enter closing a
/// polygon or magnetic lasso, Backspace taking its last anchor off, and
/// Enter (with Shift or Mod) selecting a placed shape.
fn gesture(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::gesture(press, context.pressing, context.sized)
        .or_else(|| keys::outline(press, context.tracing))
        .or_else(|| keys::anchors(press, context.anchoring))
        .or_else(|| keys::place(press, context.placed))
        .map(Action::Canvas)
}

/// The window: Delete (what's selected; with nothing selected the layer,
/// or Promise's picture in hand), Enter (Promise's commit), the hand and
/// fit, undo and redo, the selection's keys, the layer order and the
/// merges, Mod + X to cut, Mod + U for ADJUST, F10 for the menu bar, and the letters: the tools', Q for Select, X
/// and Shift + D for the Brush's greys (plain D is Dust, on a mask or off
/// it, as in Z: [470], [472]), M for a mask, `\` to view it, Y for Mirror,
/// H to flip, C for Clip to canvas.
fn window(press: &KeyPress, context: &Context) -> Option<Action> {
    use slint::platform::Key;
    let command = |id: &'static str| Some(Action::Command(id));
    if press.is(Key::F10) && !press.command {
        return Some(Action::Menus);
    }
    if (press.is(Key::Delete) || press.is(Key::Backspace)) && !press.command && !press.shift {
        return command(match (context.selected, context.toolset) {
            (true, _) => "select.delete",
            (false, Toolset::Promise) => "hand.throw",
            (false, _) => "layer.delete",
        });
    }
    if press.is(Key::Return) && !press.command {
        return command("hand.commit");
    }
    if let Some(key) = keys::navigation(press) {
        return Some(Action::Canvas(key));
    }
    let shared = keys::history(press)
        .or_else(|| keys::selection(press))
        .or_else(|| keys::arrange(press))
        .or_else(|| keys::merge(press));
    if let Some(key) = shared {
        return command(match key {
            CanvasKey::Undo => "edit.undo",
            CanvasKey::Redo => "edit.redo",
            CanvasKey::Arrange(Arrange::Up) => "layer.up",
            CanvasKey::Arrange(Arrange::Down) => "layer.down",
            CanvasKey::Arrange(Arrange::Top) => "layer.top",
            CanvasKey::Arrange(Arrange::Bottom) => "layer.bottom",
            CanvasKey::Merge(Merge::Visible) => "layer.merge-visible",
            CanvasKey::Merge(_) => "layer.merge",
            CanvasKey::Select(SelectKey::All) => "select.all",
            CanvasKey::Select(SelectKey::Deselect) => "select.deselect",
            CanvasKey::Select(SelectKey::Reselect) => "select.reselect",
            CanvasKey::Select(SelectKey::Invert) => "select.invert",
            CanvasKey::Select(SelectKey::Feather) => "select.feather",
            CanvasKey::Select(SelectKey::Delete) => "select.delete",
            CanvasKey::Select(SelectKey::Copy) => "select.copy",
            CanvasKey::Select(SelectKey::Cut) => "select.cut",
            _ => return None,
        });
    }
    let letter = press.text.to_lowercase();
    if press.command {
        return match letter.as_str() {
            // Promise's Cut, and Minimal's; Z's Mod + X is its clipboard's,
            // which no round has.
            "x" if !press.shift && context.toolset != Toolset::Full => command("select.cut"),
            "i" if !press.shift && context.on_mask => command("mask.invert"),
            "u" if !press.shift => command("layer.hsl"),
            _ => None,
        };
    }
    let either = |plain: &'static str, shifted: &'static str| command(if press.shift { shifted } else { plain });
    match letter.as_str() {
        "x" if context.on_mask => return command("brush.swap"),
        "d" if press.shift && context.on_mask => return command("brush.reset"),
        "\\" => return command("mask.view"),
        "c" if !press.shift => return command("image.clip"),
        "y" => return either("image.mirror", "image.mirror-duplicate"),
        "h" => return either("layer.flip-h", "layer.flip-v"),
        "q" => return either("tool.select-next", "tool.select-back"),
        "m" => return either("mask.add", "mask.add-hidden"),
        _ => {}
    }
    if press.shift {
        return None;
    }
    Kind::ALL
        .into_iter()
        .filter(|&tool| !tool.makes_selection() || tool == Kind::Shape)
        .find(|&tool| tools::key(tool).eq_ignore_ascii_case(&letter))
        .map(|tool| Action::Command(bench::tool_id(tool)))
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
    use zyme_impress::wire::Blob;

    fn png(width: u32, height: u32) -> Blob {
        let pixels = RgbaImage::from_pixel(width, height, image::Rgba([200, 40, 40, 255]));
        Blob::from(zyme_canvas::export::encode(&pixels).expect("png"))
    }

    fn press(text: &str, command: bool, shift: bool) -> KeyPress {
        KeyPress { text: text.to_owned(), command, shift, ..KeyPress::default() }
    }

    #[test]
    fn only_the_dealt_pictures_become_layers() {
        let pictures: Vec<Picture> = (0..5)
            .map(|n| Picture { name: format!("p{n}.png"), bytes: png(400 + n * 10, 300) })
            .chain([Picture { name: "broken.png".to_owned(), bytes: Blob::from(&b"not a picture"[..]) }])
            .collect();
        let building = Building::new(1, &pictures, Shape::Square);
        let dropped = building.layer_of(2).expect("a dealt picture");
        assert_eq!((dropped.name.as_str(), dropped.derived_from.as_str()), ("p2", "p2.png"));
        // Fitted as Z lands a picture: 65% of the canvas on its longer side.
        assert_eq!(dropped.pixels.width(), (2000.0 * 0.65_f32).round() as u32);
        // On a portrait canvas the wide picture is held to 65% of its width.
        let portrait = Building::new(1, &pictures, Shape::Portrait).layer_of(2).expect("a dealt picture");
        assert_eq!(portrait.pixels.width(), (1500.0 * 0.65_f32).round() as u32);
        assert!(building.layer_of(5).is_none(), "a picture that can't be read lands nothing");
        assert!(building.layer_of(6).is_none(), "nothing past the deal");
        assert!(building.pictures[0].thumb.as_ref().is_some_and(|t| t.width() == THUMB));
    }

    /// No key, with any modifier and in any state, asks to bring something in
    /// or send something out by hand.
    #[test]
    fn no_key_imports_or_exports() {
        let keys: Vec<String> = (' '..='~').map(String::from).collect();
        for toolset in Toolset::ALL {
            for (selected, on_mask) in [(false, false), (true, false), (false, true)] {
                let context = Context { selected, on_mask, ..Context::at_rest(toolset) };
                for (key, held) in keys.iter().flat_map(|key| (0..8).map(move |held| (key, held))) {
                    let (command, shift, alt) = (held & 1 != 0, held & 2 != 0, held & 4 != 0);
                    let press = KeyPress { text: key.clone(), command, shift, alt, ..KeyPress::default() };
                    let Some(action) = dispatch(&press, &context) else { continue };
                    let said = format!("{action:?}").to_lowercase();
                    for word in ["file", "open", "import", "paste", "save", "export", "clipboard"] {
                        assert!(!said.contains(word), "{toolset:?}: {press:?} asks for {said}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_keys_are_the_toolset_s() {
        let at =
            |toolset, text: &str, command, shift| dispatch(&press(text, command, shift), &Context::at_rest(toolset));
        let command = |id| Some(Action::Command(id));
        // What every toolset has: the hand and fit.
        for toolset in Toolset::ALL {
            assert_eq!(at(toolset, "0", false, false), Some(Action::Canvas(CanvasKey::Fit)));
            assert_eq!(at(toolset, "v", false, false), command("tool.move"));
            assert_eq!(at(toolset, "e", false, false), command("tool.erase"));
            assert_eq!(at(toolset, "q", false, false), command("tool.select-next"));
            // No paste, no import, no open, no save, in any of them.
            for (text, with_mod) in [("v", true), ("i", true), ("o", true), ("s", true), ("i", false)] {
                assert_eq!(at(toolset, text, with_mod, false), None, "{toolset:?}: {text} with Mod {with_mod}");
            }
        }
        // Undo is Full's and Minimal's; Promise has none.
        assert_eq!(at(Toolset::Full, "z", true, false), command("edit.undo"));
        assert_eq!(at(Toolset::Minimal, "Z", true, true), command("edit.redo"));
        assert_eq!(at(Toolset::Promise, "z", true, false), None);
        // Mod + U is ADJUST, which Promise's strips aren't; F10 the menus.
        assert_eq!(at(Toolset::Full, "u", true, false), command("layer.hsl"));
        assert_eq!(at(Toolset::Minimal, "u", true, false), command("layer.hsl"));
        assert_eq!(at(Toolset::Promise, "u", true, false), None);
        assert_eq!(
            at(Toolset::Minimal, &String::from(char::from(slint::platform::Key::F10)), false, false),
            Some(Action::Menus)
        );
        // Esc lets go of a layer row being dragged before anything else.
        let dragging = Context { dragging: true, ..Context::at_rest(Toolset::Full) };
        assert_eq!(dispatch(&press("\u{1b}", false, false), &dragging), Some(Action::CancelDrag));
        assert_eq!(at(Toolset::Minimal, "]", true, false), command("layer.up"));
        assert_eq!(at(Toolset::Promise, "]", true, false), None, "Promise has no stack to arrange");
        // Delete: the layer, or Promise's picture in hand; what's selected first.
        assert_eq!(at(Toolset::Minimal, "\u{7f}", false, false), command("layer.delete"));
        assert_eq!(at(Toolset::Promise, "\u{7f}", false, false), command("hand.throw"));
        let selected = Context { selected: true, ..Context::at_rest(Toolset::Promise) };
        assert_eq!(dispatch(&press("\u{7f}", false, false), &selected), command("select.delete"));
        // Enter commits in Promise's toolset alone.
        assert_eq!(at(Toolset::Promise, "\n", false, false), command("hand.commit"));
        assert_eq!(at(Toolset::Full, "\n", false, false), None);
        // Full's own: masks, merges, Mirror, copy to a new layer.
        for (text, with_mod, shift, id) in [
            ("m", false, false, "mask.add"),
            ("M", false, true, "mask.add-hidden"),
            ("e", true, false, "layer.merge"),
            ("y", false, false, "image.mirror"),
            ("j", true, false, "select.copy"),
            ("c", false, false, "image.clip"),
        ] {
            assert_eq!(at(Toolset::Full, text, with_mod, shift), command(id));
            for toolset in [Toolset::Promise, Toolset::Minimal] {
                assert_eq!(at(toolset, text, with_mod, shift), None, "{toolset:?} has no {id}");
            }
        }
        // Gwarp on G and Dust on D, as Z's and Promise's ([470]); W and N
        // are free. On a mask D is still Dust; Shift + D resets the
        // Brush's greys, and X swaps them.
        assert_eq!(at(Toolset::Full, "g", false, false), command("tool.warp"));
        assert_eq!(at(Toolset::Promise, "d", false, false), command("tool.noise"));
        assert_eq!(at(Toolset::Full, "s", false, false), command("tool.smudge"));
        for free in ["w", "n"] {
            assert_eq!(at(Toolset::Full, free, false, false), None, "{free} is free");
        }
        let on_mask = Context { on_mask: true, ..Context::at_rest(Toolset::Full) };
        assert_eq!(dispatch(&press("d", false, false), &on_mask), command("tool.noise"), "D is Dust on a mask");
        assert_eq!(dispatch(&press("D", false, true), &on_mask), command("brush.reset"));
        assert_eq!(dispatch(&press("x", false, false), &on_mask), command("brush.swap"));
        assert_eq!(at(Toolset::Full, "D", false, true), None, "Shift + D only on a mask");
        // Mod + X cuts in Promise and Minimal; Z's is its clipboard's.
        assert_eq!(at(Toolset::Promise, "x", true, false), command("select.cut"));
        assert_eq!(at(Toolset::Full, "x", true, false), None);
        let sizing = Context { sized: true, ..Context::at_rest(Toolset::Minimal) };
        assert_eq!(dispatch(&press("]", false, false), &sizing), Some(Action::Canvas(CanvasKey::Size(5.0))));
        // Promise's sheet takes the keys: Enter applies, Esc cancels.
        let sheet = Context { sheet: true, ..Context::at_rest(Toolset::Promise) };
        assert_eq!(dispatch(&press("\n", false, false), &sheet), command("effect.apply"));
        assert_eq!(dispatch(&press("\u{1b}", false, false), &sheet), command("effect.cancel"));
        assert_eq!(dispatch(&press("b", false, false), &sheet), Some(Action::Canvas(CanvasKey::Swallow)));
    }

    #[test]
    fn the_clock_rounds_up() {
        assert_eq!(clock(Duration::from_secs(300)), "5:00");
        assert_eq!(clock(Duration::from_millis(29_001)), "0:30");
        assert_eq!(clock(Duration::from_millis(1)), "0:01");
        assert_eq!(clock(Duration::ZERO), "0:00");
    }
}
