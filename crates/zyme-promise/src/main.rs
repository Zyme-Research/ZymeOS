//! Promise: Z's destructive companion, with no undo (`apps/promise.md`).
//! There's no layer stack: a picture in hand over a ground, the ground
//! everything already committed as one layer of pixels. Pictures come in
//! blind from its input folder (`~/Zyme` unless it's set elsewhere in its
//! settings, which are its entry in the central `io.json`), by drops on
//! the canvas, as Z's ([203]), and pasted when copied in Files or on the
//! desktop ([250]: Mod + V and Edit ▸ Paste at the view's centre, the
//! canvas's right-click Paste where it was clicked, each as a drop there;
//! the file clipboard `zyme_filing::clipboard` is only read, so a cut in
//! Files stays there to move); the next one in commits the last, as Enter
//! and Save do, and Delete throws it away. Blur,
//! noise, erase, smudge and warp work the picture in hand, and with nothing
//! in hand the brushes work the ground. Nothing can be taken back.
//!
//! The canvas is `zyme-canvas`: the camera, the layers and their flatten,
//! the brushes, warp, resizing and the gestures. The ground is a plain layer
//! of it, the canvas's size, under the picture in hand; a commit is its
//! Flatten image, which bakes the picture's blend and opacity in through
//! `zyme-format`'s compositing and crops what hangs off the canvas. Promise
//! adds its opinion on top: its tools and their letters (`tools`), Move's
//! turns, distorts, skews and flips with no pose kept, so each release
//! resamples what's there and a warp is one release ([206],
//! `Canvas::keeping_poses`), the blind
//! import, the hand and the ground, its key table (`keys`), its menus
//! (`menus`), the tool bar as the settings arrange it (`toolbar`) and its
//! window (`ui/app.slint`).
//!
//! The window is Z's with less in it ([204]): a top bar with the mark, the
//! menu bar's titles, the file name and Save; an options bar for the tool
//! in hand; the tools down the left; the picture in hand's blend and
//! opacity on the right; a status strip along the bottom, which also names
//! the last commitment until the next replaces it ([237], `commitment`).
//! Every command is
//! in a menu with its key, the item going by its id as the key's action
//! (`Studio::menu`). Save asks once for a name and saves in place after
//! (no Save As); Export as PNG writes the canvas into the output folder, as
//! Z's (`zyme_canvas::export`); both commit first. Closing the window on an
//! unsaved piece opens the close sheet, as Z's ([151]).
//!
//! Blur, Noise and Erase take a tip from the Brushes menu beside Size, as
//! Z's do ([205], Z's [185]): Round or a Brushes mask, the list read
//! off the UI thread each time it opens, each tool's tip and spacing kept
//! in `promise.json` (`zyme_canvas::tips`, shared with Z). Smudge stays
//! round.
//!
//! ADJUST ([207]) is Z's five rows with nothing kept, each a jog strip
//! (`@zyme`'s `ZJogStrip`, [236]) with no handle and nothing to snap back
//! to: a push is live on the picture in hand (or the ground, with nothing
//! in hand) while held, and baked into the pixels at the release by Z's own
//! Rasterise; Esc during the push backs out. Image ▸ Blur…, Noise… and
//! Hue/Saturation… (`effects`) commit the picture in hand and open a sheet
//! that previews the effect on the ground, Apply baking it in through
//! `Canvas::bake_effect` (the maths of Z's adjustment layers) and Cancel
//! putting the ground back. No adjustment layer is ever made: the canvas's
//! `adjustments` switch stays off.
//!
//! Select ([208]) is a cutting tool: Z's one Select tool on Q with its
//! seven kinds, modes and options (`zyme_canvas::select`, shared with Z),
//! on the picture in hand or, with nothing in hand, the ground. Select ▸
//! All, Deselect, Reselect, Inverse and Feather… are Z's; a selection is
//! never saved. What it's for: Delete clears what's selected, and Cut
//! (Mod + X) lifts it out as the new picture in hand, committing what was
//! in hand without it. No Copy or Copy to new layer (Paste takes only
//! what Files copied), no masks. With
//! a selection the brushes reach only inside it (the canvas's `confined`
//! switch), and so do ADJUST and the Image sheets. Cut out subject runs
//! `zyme-matte` on the picture in hand on a thread (`zyme_matte::subject`,
//! shared with Z) and erases everything but the subject, for good.
//!
//! The picture in hand goes out as Z's layer does ([224]): File ▸ Export
//! picture as PNG (Mod + Alt + Shift + W, Z's Export layer as PNG) writes
//! what's selected of it, or all of it, trimmed, into the output folder,
//! and a Mod + drag on it with Move lands on Files or the desktop as that
//! PNG (`zyme_canvas::drag`, Z's), Mod on a corner still distorting.
//! Neither commits it. `zyme-promise PICTURE` lands the picture in hand on
//! the empty canvas as a drop would.
//!
//! Shape ([225]) is Z's Shape as a cookie cutter: U drags out one of Z's
//! seven primitives or a `.zb` from the shape library (`~/Zyme/shapes`,
//! `zyme_canvas::library`, shared with Z), moved, scaled and turned with
//! Z's handles; Enter commits it to the selection (Shift adds, Mod
//! subtracts), and what the selection then does is Select's: Delete clears,
//! Cut lifts into hand, the brushes and ADJUST reach only inside it. While
//! a shape is placed Enter is the shape's (the tool's scope, `keys`), not
//! the commit of the picture in hand. New shapes come from the picture in
//! hand's alpha or brightness (or the ground's, with nothing in hand) or
//! from the selection, saved into the library as Z's are.

mod commitment;
mod effects;
mod keys;
mod menus;
mod toolbar;
mod tools;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use std::time::Duration;

use futures_channel::oneshot;
use image::GrayImage;
use slint::{ComponentHandle, DataTransfer, ModelRc, SharedString, VecModel};
use zyme_canvas::keys::{CanvasKey, MOD};
use zyme_canvas::rect::Rect;
use zyme_filing::clipboard::Clipboard;
// Select's kinds ([166]), shared with Z ([208]).
use zyme_canvas::select::{self, Member};
use zyme_canvas::selection::{self, Selection};
use zyme_canvas::{
    Canvas, Combine, Finish, Flip, Ground, Kind, Merge, Pressed, SelectKey, Tool as _, Trace, Unlimited,
};
use zyme_canvas::{drag, export, piece};
// New's sizes ([223]): Z's presets, limits and the size remembered.
use zyme_canvas::size::{self, Remembered};
// The Brushes menu's list and each tool's tip ([205]), shared with Z.
use zyme_canvas::tips as brushes;
// The Shape tool's picker ([225]), Z's ([88]).
use zyme_canvas::library as shapes;
use zyme_format::{Adjust, Blend, Effect, Layer, RgbaImage};
use zyme_io::recent::Recent;
use zyme_io::{AppIo, Config, Draw, settings};
// Cut out subject ([87]), shared with Z ([208]).
use zyme_matte::subject;

use commitment::{Commitment, Target};
use effects::Whole;
use keys::{Action, Context};
use toolbar::Toolbar;
use tools::Tool;

slint::include_modules!();

// The canvas on screen: `redraw`, the `show_*`, `ask_frame`, `key_press`
// and `wire_canvas`, shared with Z.
zyme_canvas::canvas_glue!(App, Studio);
zyme_canvas::studio_glue!(App, Studio, "Promise", SLUG, saved: Studio::saved);
zyme_canvas::brush_glue!(App);

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// The selection tools' modes, in the options bar's order, as Z's: New,
/// Add, Subtract, Intersect ([96]).
const COMBINES: [Combine; 4] = [Combine::Replace, Combine::Add, Combine::Subtract, Combine::Intersect];

/// What a cut from the ground is called in hand ([208]); one from the
/// picture in hand keeps its name.
const CUT_FROM_GROUND: &str = "Cut from the ground";

/// The canvas's kinds of Promise's tools: those that take a tip are kept
/// (`brushes::Brushes::open`).
const KINDS: [Kind; 6] = [Kind::Move, Kind::Blur, Kind::Noise, Kind::Erase, Kind::Smudge, Kind::Warp];

/// The ground's name: everything committed, one layer the canvas's size.
const GROUND: &str = "Ground";

/// Promise's name in the central input/output config, and its settings
/// file's (`promise.json`).
const SLUG: &str = "promise";

/// The longer side of a drag out's image, in pixels ([224]).
const DRAG_SIDE: u32 = 96;

/// Export as PNG's name for a piece not yet saved, as the save dialog
/// offers `untitled.zyme`.
const UNTITLED: &str = "untitled";

/// How often a change to the config made elsewhere is looked for: the
/// tick Files follows it on.
const TICK: Duration = Duration::from_secs(1);

struct Studio {
    /// The piece, the camera, the tool in hand and the gesture.
    canvas: Canvas<Tool>,
    /// Its entry in `io.json`: where it draws from and where Save opens.
    /// `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    importing: bool,
    /// Export as PNG or Export picture as PNG is writing: one at a time.
    exporting: bool,
    /// What a press offers to drag out of Promise as a PNG ([224], Z's
    /// [117]): the picture in hand.
    outbox: drag::Outbox,
    /// The tool bar as the settings arrange it, kept in `promise.json`.
    toolbar: Toolbar,
    /// The brushes that reveal: each one's tip and spacing, and the
    /// Brushes menu's list ([205]).
    brushes: brushes::Brushes,
    /// The Shape tool's picker ([225]): the primitives and the shape
    /// library, Z's.
    shapes: shapes::Library,
    /// Shape from layer brightness: the threshold and the softness, in
    /// levels (0–255), as Z's. For the session.
    threshold: f32,
    shape_softness: f32,
    /// The save dialog is open.
    asking_where: bool,
    /// New was pressed once on an unsaved piece.
    confirm_new: bool,
    /// The size New offers ([223]): the last one it made, kept in
    /// `promise.json`. A launch's first piece is this size.
    sizes: Remembered,
    /// File ▸ Open recent's pieces, shared with Z ([484]).
    recent: Recent,
    /// No picture has landed in this piece yet: the first starts it from a
    /// fit.
    blank: bool,
    /// An ADJUST strip is being pushed ([207], [236]): its change is live on the
    /// current layer until the release bakes it. It holds whether the piece
    /// was unsaved before, for a back out to leave it so.
    adjusting: Option<bool>,
    /// The ADJUST drag under way was backed out of (Esc) or baked early (a
    /// commit): nothing more happens until it's let go.
    backed_out: bool,
    /// The Image sheet open ([207]), its effect previewed on the ground.
    sheet: Option<Sheet>,
    /// An ADJUST drag that began with a selection ([208]): the layer's
    /// pixels as the drag found them, each change baked from them inside
    /// the selection (`adjusted_within`), so it's live where it lands.
    adjust_held: Option<RgbaImage>,
    /// Select's kind last used ([208], Z's [166]): Q and the Select slot
    /// take it up. For the session.
    last_member: Member,
    /// Cut out subject ([208]): the newest request's number while it's out
    /// (an older one landing is dropped), how many have been made, and
    /// what came back during a press, landing at its release.
    cutting: Option<u64>,
    requests: u64,
    landed: Option<Cutout>,
    /// Counts each time the picture in hand is replaced, committed,
    /// thrown away, flipped, moved or warped, so a cut-out made for one
    /// picture never erases another, or this one turned.
    hands: u64,
    status: String,
    /// The last commitment ([237]): the status strip names it until the
    /// next one replaces it (`commitment`). None in a new piece.
    commitment: Option<Commitment>,
    /// The ADJUST push under way, as it stands: what a bake names.
    pushed: Adjust,
    /// The file clipboard every Zyme process shares ([250]); in tests one
    /// that is always empty unless a test points it at a scratch folder.
    files: Clipboard,
    /// It held pictures when last read (`paste_check`): Paste is on.
    files_pastable: bool,
    /// Where the canvas was last right-clicked, in the view: where its
    /// menu's Paste lands a picture.
    menu_point: (f32, f32),
}

/// A cut-out that came back ([208]): the picture in hand's alpha with
/// only its subject left, for the hand it was asked for (`Studio::hands`).
struct Cutout {
    hand: u64,
    alpha: GrayImage,
}

/// An Image sheet ([207]): a whole-canvas effect previewed on the ground,
/// baked there by Apply or taken away by Cancel.
struct Sheet {
    /// The effect as its settings stand: what the ground shows.
    effect: Effect,
    /// The ground's pixels as the sheet found them: each preview starts
    /// from them, and Cancel puts them back.
    held: RgbaImage,
    /// Whether the piece was unsaved when it opened (the commit before it
    /// included), for Cancel to leave it so.
    unsaved: bool,
}

/// What a press in the view comes to ([224]).
enum Down {
    /// The canvas's own: a pan, a resize, the tool's.
    Canvas,
    /// A lift: the picture in hand's file offered to drag out of Promise,
    /// and its drag image.
    Lifted(Vec<PathBuf>, slint::Image),
    /// A lift with nothing to carry.
    Nothing,
}

/// What a key's action leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// The studio changed: show it.
    Show,
    Import,
    /// Save: commits, then asks for a name the first time.
    Save,
    /// Export as PNG: commits, then writes the canvas.
    Export,
    /// Export picture as PNG ([224]): writes the picture in hand, which
    /// stays in hand.
    ExportPicture,
    /// Open (`true`) or close the Keys sheet.
    Sheet(bool),
    /// The settings panel opened, or closed.
    Settings,
    CloseSettings,
    /// F10: the menu bar.
    MenuBar,
    /// Esc during a tool row's drag in the settings.
    CancelDrag,
    /// An Image sheet opened: its settings go into the window.
    EffectSheet,
    /// Open (`true`) or close the feather sheet ([208]).
    FeatherSheet(bool),
    /// Open (`true`) or close New's size sheet ([223]).
    SizeSheet(bool),
    /// Cut out subject: the picture in hand to the model, on a thread.
    CutOut,
    /// Pictures copied in Files to read and land in hand at the canvas
    /// point ([250]), as dropped ones do.
    Paste(Vec<PathBuf>, (i32, i32)),
    /// File ▸ Open recent's piece to land in hand, as `zyme-promise
    /// PICTURE` lands one ([484]).
    OpenRecent(PathBuf),
    /// Open recent's list changed (Clear list, or a piece gone): shown again.
    ShowRecent,
    Nothing,
}

impl Studio {
    /// A studio on a new piece at the size New last made (`sizes`): the
    /// piece's for good, as nothing in Promise resizes the canvas ([223]).
    fn new(io: Option<AppIo>, sizes: Remembered) -> Studio {
        // No kept pose or lattice ([206]): every transform's release
        // resamples the pixels as they are, and a warp is one release.
        // Promise's alpha is its own design (a picture in hand over a
        // ground, [336]): the view keeps white where the canvas is clear.
        let mut canvas =
            Canvas::new(&Tool::CANVAS, Unlimited, sizes.size()).keeping_poses(false).on_ground(Ground::White);
        // With a selection the brushes reach only inside it ([208]).
        canvas.confined = true;
        lay_ground(&mut canvas);
        // The shape library is Z's, `shapes` in `~/Zyme` ([225]); without a
        // home there are only the primitives.
        let shapes = shapes::Library::open(io.as_ref().map(|io| io.config().home().join(shapes::FOLDER)));
        if let Some(stencil) = shapes.stencil() {
            canvas.choose_stencil(stencil);
        }
        // File ▸ Open recent's list, shared with Z in recent.json beside
        // io.json ([484]).
        let recent = Recent::open(io.as_ref().and_then(|io| Recent::shared(io.config().file())));
        Studio {
            canvas,
            recent,
            io,
            draw: Draw::new(),
            importing: false,
            exporting: false,
            outbox: drag::Outbox::new(SLUG),
            toolbar: Toolbar::open(None),
            brushes: brushes::Brushes::open(None, &KINDS),
            shapes,
            threshold: 128.0,
            shape_softness: 32.0,
            asking_where: false,
            confirm_new: false,
            sizes,
            blank: true,
            adjusting: None,
            backed_out: false,
            sheet: None,
            adjust_held: None,
            last_member: select::DEFAULT,
            cutting: None,
            requests: 0,
            landed: None,
            hands: 0,
            status: String::new(),
            commitment: None,
            pushed: Adjust::default(),
            files: if cfg!(test) { Clipboard::nowhere() } else { Clipboard::user() },
            files_pastable: false,
            menu_point: (0.0, 0.0),
        }
    }

    /// A picture is in hand: the layer over the ground.
    fn in_hand(&self) -> bool {
        self.canvas.piece.doc.layers.len() > 1
    }

    /// The picture in hand's name, if there's one.
    fn hand_name(&self) -> Option<String> {
        self.canvas.piece.doc.layers.get(1).map(|layer| layer.props.name.clone())
    }

    /// What a commitment is made to now: the picture in hand, or the
    /// ground.
    fn target(&self) -> Target {
        self.hand_name().map_or(Target::Ground, Target::Picture)
    }

    /// Move turns, distorts and skews the picture in hand ([206]), never
    /// the ground: transforms are on only while there's one, so a Mod
    /// press on the ground's corner pans and no turn cursor shows there.
    /// Called wherever a picture comes into hand or leaves it.
    fn hand_changed(&mut self) {
        self.canvas.transforms = self.in_hand();
    }

    /// A press in the view at the screen point (`x`, `y`): a lift out of
    /// Promise (`lifts_at`), a pan, a brush resize, or the tool's
    /// (`Canvas::pointer_down`).
    fn pointer_down(&mut self, x: f32, y: f32, control: bool) -> Down {
        self.hand_changed();
        if self.sheet.is_some() {
            return Down::Canvas;
        }
        if self.lifts_at(x, y, control) {
            return self.lift();
        }
        if self.empty_handed(control) {
            return Down::Canvas;
        }
        if let Some(pressed) = self.canvas.pointer_down(x, y, control) {
            self.pressed(pressed);
        }
        self.moves_the_hand();
        Down::Canvas
    }

    /// A press at the screen point (`x`, `y`) lifts the picture in hand
    /// out of Promise ([224], Z's [117]): Mod held, Move in hand, and the
    /// point on the picture's bounds, or with a selection inside it (at
    /// least half selected, as Z's). On one of the picture's corners Mod
    /// still distorts it ([206]), and off the picture, Space held, or with
    /// nothing in hand it still pans.
    fn lifts_at(&self, x: f32, y: f32, control: bool) -> bool {
        let canvas = &self.canvas;
        if !self.in_hand() || !(control || canvas.hand.control()) || canvas.hand.space() || canvas.tool() != Tool::Move
        {
            return false;
        }
        let (x, y) = canvas.camera.to_canvas(x, y);
        if canvas.distorts_at(x, y) {
            return false;
        }
        let (px, py) = (x.floor() as i32, y.floor() as i32);
        if let Some(selection) = canvas.selection() {
            return selection.at(px, py) >= 128;
        }
        let Some(layer) = canvas.piece.layer() else { return false };
        let (width, height) = layer.pixels().dimensions();
        let (dx, dy) = (i64::from(px) - i64::from(layer.props.x), i64::from(py) - i64::from(layer.props.y));
        (0..i64::from(width)).contains(&dx) && (0..i64::from(height)).contains(&dy)
    }

    /// The lift's part: what's selected of the picture in hand, or all of
    /// it, cut as Export picture as PNG cuts it (`Canvas::part`), offered
    /// as `<picture name>.png`, with its thumbnail to drag. Always a copy:
    /// the picture stays in hand, uncommitted. Nothing showing says so and
    /// lifts nothing; the press does nothing else either way.
    fn lift(&mut self) -> Down {
        self.confirm_new = false;
        let (Some(layer), Some(pixels)) = (self.canvas.piece.layer(), self.canvas.part()) else {
            self.status = "Nothing of the picture in hand shows in the selection: nothing to drag.".to_owned();
            return Down::Nothing;
        };
        let name = export::stem(&layer.props.name);
        let image = drag_image(&pixels);
        let paths = self.outbox.offer(vec![drag::Part { name, pixels: drag::Pixels::Cut(pixels) }]);
        if paths.is_empty() {
            self.status = "Couldn't make a file to drag.".to_owned();
            return Down::Nothing;
        }
        self.status = String::new();
        Down::Lifted(paths, image)
    }

    /// A drag out of the view started: it waits for its file, and one that
    /// can't be written says so.
    fn drag_began(&mut self) {
        if let Err(e) = self.outbox.began() {
            self.status = format!("Couldn't make the PNG to drag: {e}");
        }
    }

    /// A press started: a Move or Warp may move the picture in hand's
    /// pixels about, so a cut-out asked for before it lands on nothing.
    fn moves_the_hand(&mut self) {
        if matches!(self.canvas.tool(), Tool::Move | Tool::Warp) && self.canvas.pressing() {
            self.hands += 1;
        }
    }

    /// Move's double-click at the screen point (`x`, `y`) ([129], [385]):
    /// on the picture in hand it shows its handles again, which a click
    /// off every picture put away, and with them put away Move does
    /// nothing (`zyme-canvas`'s rule). Never on the ground: it stays
    /// underneath, never current while a picture is in hand. True if the
    /// handles came back.
    fn double_click(&mut self, x: f32, y: f32) -> bool {
        let (cx, cy) = self.canvas.camera.to_canvas(x, y);
        let on_hand = self.in_hand() && self.canvas.piece.layer_at(cx, cy) == Some(1);
        on_hand && self.canvas.double_click(x, y)
    }

    /// A press on the canvas at (`x`, `y`), for the tool in hand.
    #[cfg(test)]
    fn press(&mut self, x: f32, y: f32) {
        self.hand_changed();
        if self.empty_handed(false) {
            return;
        }
        let pressed = self.canvas.press(x, y);
        self.pressed(pressed);
        self.moves_the_hand();
    }

    /// Move and Warp act on the picture in hand alone, never the ground: with
    /// nothing in hand a press of theirs (not a pan) does nothing, and says
    /// so. True if it stopped the press.
    fn empty_handed(&mut self, control: bool) -> bool {
        let tool = self.canvas.tool();
        let stopped = !self.in_hand() && matches!(tool, Tool::Move | Tool::Warp) && !control && !self.canvas.hand_out();
        if stopped {
            self.confirm_new = false;
            self.status = format!("Nothing in hand to {}.", tool.name().to_lowercase());
        }
        stopped
    }

    /// The picture in hand merged into the ground, its blend mode and
    /// opacity baked and what hangs off the canvas cropped (Flatten image),
    /// leaving nothing in hand. Not during a press. True if it committed.
    /// An ADJUST drag under way is baked first, whatever it's on, so no
    /// adjustment is ever left as a value (a save writes none).
    fn commit(&mut self) -> bool {
        self.settle_adjust();
        let Some(name) = self.hand_name() else { return false };
        if !self.canvas.merge(Merge::Flatten) {
            return false;
        }
        self.canvas.piece.rename_layer(0, GROUND);
        self.hand_changed();
        self.hands += 1;
        self.commitment = Some(Commitment::Committed(name));
        true
    }

    /// Enter, or Edit ▸ Commit to the ground: commits, and says so.
    fn enter(&mut self) {
        if self.canvas.pressing() {
            return;
        }
        self.confirm_new = false;
        self.status = if self.commit() { "Committed to the ground." } else { "Nothing in hand to commit." }.to_owned();
    }

    /// Delete: the picture in hand thrown away for good, leaving nothing in
    /// hand. Not during a press.
    fn throw_away(&mut self) {
        if self.canvas.pressing() {
            return;
        }
        self.confirm_new = false;
        self.settle_adjust();
        if let Some(name) = self.hand_name() {
            if self.canvas.delete_layers() {
                self.status = "Thrown away.".to_owned();
                self.hands += 1;
                self.commitment = Some(Commitment::ThrownAway(name));
            }
        } else {
            self.status = "Nothing in hand to throw away.".to_owned();
        }
        self.hand_changed();
    }

    /// Flip horizontal (`across`, H) or vertical (Shift + H, or Edit ▸
    /// Flip): the picture in hand flipped in place for good, as Z's
    /// ([90]); never the ground. Not during a press. True if it flipped.
    fn flip(&mut self, across: bool) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        let Some(name) = self.hand_name() else {
            self.status = "Nothing in hand to flip.".to_owned();
            return false;
        };
        let done = self.canvas.flip(Flip { across, down: !across });
        if done {
            self.hands += 1;
            self.status = (if across { "Flipped horizontal." } else { "Flipped vertical." }).to_owned();
            self.commitment = Some(Commitment::Flipped { name, across });
        }
        done
    }

    /// A picture read for Import lands in hand, the one there committed
    /// first. A press still under way when it arrives is let go first, so
    /// the commit can be made.
    fn land(&mut self, name: String, pixels: RgbaImage, derived_from: String) {
        if self.canvas.pressing() {
            self.canvas.pointer_up();
        }
        if self.in_hand() && !self.commit() {
            self.status = format!("Couldn't commit the picture in hand: {name} wasn't placed.");
            return;
        }
        self.canvas.piece.place(name, pixels, derived_from);
        self.hand_changed();
        self.hands += 1;
    }

    /// Pictures dropped on the canvas ([203]), read and fitted
    /// (`piece::read_dropped`), with how many files couldn't be. Each is an
    /// import: in the order dropped, each lands in hand centred on canvas
    /// point `at`, committing the one before, so the last is in hand. None
    /// lands during a press. The status line says how many were skipped.
    /// How many landed.
    fn dropped(&mut self, pictures: Vec<piece::Dropped>, skipped: usize, at: (i32, i32)) -> usize {
        self.landed(pictures, skipped, at, "dropped")
    }

    /// Pictures read for the canvas, dropped or pasted from Files (`what`,
    /// [250]), landing in hand as `dropped` says. How many landed.
    fn landed(&mut self, pictures: Vec<piece::Dropped>, skipped: usize, at: (i32, i32), what: &str) -> usize {
        self.confirm_new = false;
        let read = pictures.len();
        let mut landed = 0;
        if self.sheet.is_some() {
            self.status = format!("Nothing added: Apply or Cancel the {} sheet first.", self.sheet_title());
            return 0;
        }
        if !self.canvas.pressing() {
            for picture in pictures {
                if (self.in_hand() && !self.commit()) || !self.canvas.drop_layers(vec![picture], at) {
                    break;
                }
                landed += 1;
                self.hands += 1;
            }
        }
        self.hand_changed();
        let files = if skipped == 1 { "1 file".to_owned() } else { format!("{skipped} files") };
        self.status = match (landed, read, skipped) {
            (1.., _, 0) | (0, 0, 0) => String::new(),
            (1.., _, _) => format!("Skipped {files} Promise can't open."),
            (0, 0, _) => format!("Nothing added: Promise can't open the {files} {what}."),
            (0, _, _) => "Nothing added: let go of the canvas first.".to_owned(),
        };
        if landed > 0 {
            // The piece has begun where it was dropped: the next import
            // doesn't fit the view.
            self.blank = false;
        }
        landed
    }

    /// Paste ([250]): the pictures copied in Files or on the desktop, which
    /// come back as `Then::Paste` to be read and landed in hand at the
    /// view's point `at` (the view's centre without one), as dropped ones
    /// would. Promise has no copy of its own: with no picture copied there's
    /// nothing to paste.
    fn paste_at(&mut self, at: Option<(f32, f32)>) -> Then {
        self.confirm_new = false;
        let pictures = self.files.pictures();
        self.files_pastable = !pictures.is_empty();
        if pictures.is_empty() {
            self.status = "Nothing to paste: copy a picture in Files first.".to_owned();
            return Then::Show;
        }
        if self.canvas.pressing() {
            return Then::Nothing;
        }
        let (width, height) = self.canvas.camera.view();
        let (x, y) = at.unwrap_or((width / 2.0, height / 2.0));
        Then::Paste(pictures, self.canvas.drop_point(x, y))
    }

    /// Reads the file clipboard again ([250]): true if whether it holds
    /// pictures changed, so Paste should grey or not.
    fn paste_check(&mut self) -> bool {
        let pastable = !self.files.pictures().is_empty();
        pastable != std::mem::replace(&mut self.files_pastable, pastable)
    }

    /// The picture Promise was opened on ([224]), read and fitted as a
    /// drop is: it lands in hand at the canvas's centre, as a drop there
    /// would (`dropped`), and the view fits the piece. One that couldn't
    /// be read says so, naming the file.
    fn opened(&mut self, pictures: Vec<piece::Dropped>, path: &Path) {
        let (width, height) = self.canvas.piece.size();
        let centre = ((width / 2) as i32, (height / 2) as i32);
        if self.dropped(pictures, 0, centre) == 0 {
            if self.status.is_empty() {
                let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                self.status = format!("Couldn't open {name}: Promise can't read it.");
            }
            return;
        }
        self.canvas.camera.fit();
    }

    /// A press reached the tool: it says why nothing started. Only a missing
    /// layer stops one; a miss says nothing, and Promise's tools never run out.
    fn pressed(&mut self, pressed: Pressed) {
        self.confirm_new = false;
        if pressed == Pressed::NoLayer {
            self.status = "Import a picture first.".to_owned();
        }
    }

    fn pointer_up(&mut self) {
        if self.canvas.pointer_up() {
            self.marked();
        }
        self.settle_cut();
    }

    #[cfg(test)]
    fn release(&mut self) {
        if self.canvas.release() {
            self.marked();
        }
        self.settle_cut();
    }

    /// A gesture marked the pixels: whatever the status said is past.
    fn marked(&mut self) {
        self.status.clear();
    }

    /// Takes `tool` in hand, unless a gesture is under way: Select's slot
    /// at its kind last used.
    fn choose_tool(&mut self, tool: Tool) -> bool {
        if let Tool::Select(_) = tool {
            return self.pick(self.last_member);
        }
        let chosen = self.canvas.choose_tool(tool);
        if chosen {
            self.status = String::new();
            // Shapes saved elsewhere since show up when Shape is taken.
            if tool == Tool::Shape {
                self.reload_shapes();
            }
        }
        chosen
    }

    /// Reads the shape library again, keeping the chosen shape if it's
    /// still there ([225], Z's).
    fn reload_shapes(&mut self) {
        self.shapes.reload();
        if let Some(stencil) = self.shapes.stencil() {
            self.canvas.choose_stencil(stencil);
        }
    }

    /// The picker's shape `index` is the one Shape drags out (and a placed
    /// shape takes it). True if there's one there.
    fn choose_shape(&mut self, index: usize) -> bool {
        let Some(stencil) = self.shapes.choose(index) else { return false };
        self.canvas.choose_stencil(stencil);
        true
    }

    /// Shape from layer alpha, from layer brightness or from selection
    /// ([225], Z's): a new `.zb` in the shape library, made from the
    /// picture in hand (or the ground, with nothing in hand) and named
    /// after it, or from the selection, and chosen in the picker. Not
    /// during a press. What went wrong, or where it went, on the status
    /// line; true if it was saved.
    fn shape_from(&mut self, source: shapes::Source) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        let what = self.adjusts();
        let made = match source {
            shapes::Source::Selection => {
                let Some(selection) = self.canvas.selection() else {
                    self.status = "Nothing is selected.".to_owned();
                    return false;
                };
                let mask = zyme_canvas::shapes::from_selection(selection.mask());
                (mask, "selection".to_owned(), "the selection".to_owned())
            }
            shapes::Source::Alpha | shapes::Source::Brightness => {
                let Some(layer) = self.canvas.piece.layer() else { return false };
                let pixels = layer.pixels();
                let name = layer.props.name.as_str();
                if source == shapes::Source::Alpha {
                    (zyme_canvas::shapes::from_alpha(pixels), name.to_owned(), format!("{name}: alpha"))
                } else {
                    let (threshold, softness) = (self.threshold.round(), self.shape_softness.round());
                    let mask = zyme_canvas::shapes::from_brightness(pixels, threshold, softness);
                    (mask, name.to_owned(), format!("{name}: brightness {threshold} ± {softness}"))
                }
            }
        };
        let (mask, name, derived_from) = made;
        let Some(mask) = mask else {
            self.status = match source {
                shapes::Source::Alpha => format!("Nothing of {what} shows: no shape made."),
                shapes::Source::Brightness => format!("Nothing of {what} is that bright: no shape made."),
                shapes::Source::Selection => "Nothing is selected.".to_owned(),
            };
            return false;
        };
        match self.shapes.save(&name, mask, derived_from) {
            Ok(path) => {
                if let Some(stencil) = self.shapes.stencil() {
                    self.canvas.choose_stencil(stencil);
                }
                let file = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let folder = self.shapes.dir().map(pretty).unwrap_or_default();
                self.status = format!("Saved the shape {file} in {folder}.");
                true
            }
            Err(e) => {
                self.status = format!("Couldn't save the shape: {e}");
                false
            }
        }
    }

    /// Select's kind in hand ([166]); `None` for another tool.
    fn member(&self) -> Option<Member> {
        self.canvas.tool().member()
    }

    /// Picks Select's kind `member`, as Z's does: from the Select slot,
    /// the options bar's dropdown, or Q. Marquee's shape and Lasso's way go
    /// with it; an outline left open in another is dropped. False if the
    /// tool can't be taken now.
    fn pick(&mut self, member: Member) -> bool {
        if !self.canvas.choose_tool(Tool::Select(member)) {
            return false;
        }
        let changed = match (member.shape(), member.trace()) {
            (Some(shape), _) => std::mem::replace(&mut self.canvas.marquee.shape, shape) != shape,
            (_, Some(trace)) => std::mem::replace(&mut self.canvas.lasso.trace, trace) != trace,
            _ => false,
        };
        if changed {
            self.canvas.drop_outline();
        }
        self.last_member = member;
        self.status = String::new();
        true
    }

    /// Q (Shift + Q): Select at its kind last used, or with Select in hand
    /// the next kind (the previous), as Z's (`select::keyed`).
    fn key_select(&mut self, back: bool) -> bool {
        self.pick(select::keyed(self.member(), self.last_member, back))
    }

    /// The selection tools' mode, by its place in `COMBINES`.
    fn choose_combine(&mut self, index: usize) -> bool {
        let Some(&how) = COMBINES.get(index) else { return false };
        std::mem::replace(&mut self.canvas.combine, how) != how
    }

    /// The selection tool in hand's feather and anti-alias.
    fn finish(&mut self) -> Option<&mut Finish> {
        match self.canvas.tool().kind() {
            Kind::Marquee => Some(&mut self.canvas.marquee.finish),
            Kind::Lasso => Some(&mut self.canvas.lasso.finish),
            Kind::Quick => Some(&mut self.canvas.quick.finish),
            Kind::Wand => Some(&mut self.canvas.wand.finish),
            _ => None,
        }
    }

    /// The region tool in hand's tolerance (0–255); none for any other.
    fn tolerance(&mut self) -> Option<&mut u8> {
        match self.canvas.tool().kind() {
            Kind::Quick => Some(&mut self.canvas.quick.tolerance),
            Kind::Wand => Some(&mut self.canvas.wand.tolerance),
            _ => None,
        }
    }

    /// A selection operation (`Canvas::selecting`), from its key or the
    /// Select menu ([208]): All, Deselect, Reselect, Inverse, Feather, and
    /// Delete clearing what's selected of the picture in hand (or the
    /// ground) for good. One that can't act says why. True when something
    /// changed.
    fn select(&mut self, key: SelectKey) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        if key == SelectKey::Delete {
            self.settle_adjust();
        }
        let target = self.target();
        let done = self.canvas.selecting(key);
        if done && key == SelectKey::Delete {
            self.commitment = Some(Commitment::Cleared(target));
        }
        self.status = match (done, key) {
            (true, SelectKey::Delete) => format!("Cleared what's selected of {}, for good.", self.adjusts()),
            (true, _) | (false, SelectKey::Deselect) => String::new(),
            (false, _) if self.canvas.selection().is_none() => "Nothing is selected.".to_owned(),
            (false, _) => format!("Nothing of {} is selected.", self.adjusts()),
        };
        done
    }

    /// Cut (Mod + X, Edit ▸ Cut, [208]): what's selected of the picture in
    /// hand lifted out as the new picture in hand, where it was, and the
    /// rest of the one there committed to the ground without it; with
    /// nothing in hand, what's selected of the ground lifted out of it. The
    /// selection is dropped (Reselect brings it back), so Move takes the
    /// cut. Not during a press. True if it cut.
    fn cut(&mut self) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        self.settle_adjust();
        if self.canvas.selection().is_none() {
            self.status = "Nothing is selected: nothing to cut.".to_owned();
            return false;
        }
        let from_hand = self.in_hand();
        let lifted = self.canvas.copy();
        if lifted.is_empty() {
            self.status = format!("Nothing of {} is selected: nothing to cut.", self.adjusts());
            return false;
        }
        let target = self.target();
        let name = match &target {
            Target::Picture(name) => name.clone(),
            Target::Ground => CUT_FROM_GROUND.to_owned(),
        };
        self.canvas.selecting(SelectKey::Delete);
        if from_hand && !self.commit() {
            self.status = "Couldn't commit the rest of the picture in hand.".to_owned();
            return false;
        }
        if !self.canvas.paste(&lifted) {
            return false;
        }
        self.canvas.piece.rename_layer(1, &name);
        self.canvas.selecting(SelectKey::Deselect);
        self.hand_changed();
        self.hands += 1;
        self.commitment = Some(Commitment::Cut(target));
        self.status = if from_hand {
            "Cut into hand: the rest of the picture committed to the ground."
        } else {
            "Cut out of the ground into hand."
        }
        .to_owned();
        true
    }

    /// Cut out subject ([208]): what the worker needs to find the picture
    /// in hand's subject, its pixels copied as they are, the mask to come
    /// back at its own size. A newer request supersedes any still out. Not
    /// during a press; with nothing in hand, says so.
    fn cut_out(&mut self) -> Option<subject::Job> {
        if self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        self.settle_adjust();
        let layer = self.canvas.piece.doc.layers.get(1);
        let Some(layer) = layer.filter(|_| self.in_hand()) else {
            self.status = "Nothing in hand to cut out.".to_owned();
            return None;
        };
        let pixels = layer.pixels().clone();
        let size = pixels.dimensions();
        self.status = format!("Cutting out the subject of {}…", layer.props.name);
        self.requests += 1;
        self.cutting = Some(self.requests);
        self.landed = None;
        // At the layer's own size and corner, so the mask lines up with its
        // pixels, the part off the canvas too.
        Some(subject::Job { id: self.requests, pixels, at: (0, 0), canvas: size })
    }

    /// The model is downloading its weights for request `id`: its own
    /// line goes to stderr, a short one to the status line.
    fn cut_notice(&mut self, id: u64, line: &str) {
        eprintln!("zyme-promise: {line}");
        if self.cutting == Some(id) {
            self.status = "Downloading the cutout model (4.6 MB, once), then cutting out…".to_owned();
        }
    }

    /// A cut-out came back for the hand `hand`: unless a newer one
    /// superseded it, everything but the subject is erased (at the
    /// release, if a press is under way). True when the pixels changed.
    fn cut_done(&mut self, done: subject::Done, hand: u64) -> bool {
        if self.cutting != Some(done.id) {
            return false;
        }
        self.cutting = None;
        match done.result {
            Err(e) => {
                self.status = format!("Couldn't cut out the subject: {e}");
                false
            }
            Ok(alpha) => self.cut_lands(Cutout { hand, alpha }),
        }
    }

    /// A cut-out's alpha becomes the picture in hand's, for good: what the
    /// model didn't find is erased. It waits for a press under way to end;
    /// a picture replaced, committed, moved or turned since lands nothing.
    /// True when the pixels changed.
    fn cut_lands(&mut self, cutout: Cutout) -> bool {
        if cutout.alpha.iter().all(|&value| value == 0) {
            self.status = "No subject found in the picture in hand: nothing erased.".to_owned();
            return false;
        }
        if self.canvas.pressing() {
            self.landed = Some(cutout);
            return false;
        }
        let layer = self.canvas.piece.doc.layers.get(1);
        let fits = layer.is_some_and(|layer| layer.pixels().dimensions() == cutout.alpha.dimensions());
        if cutout.hand != self.hands || !self.in_hand() || !fits {
            self.status = "The picture in hand changed while cutting out: nothing erased.".to_owned();
            return false;
        }
        let Some(mut pixels) = layer.map(|layer| layer.pixels().clone()) else { return false };
        for (pixel, alpha) in pixels.pixels_mut().zip(cutout.alpha.iter()) {
            pixel[3] = *alpha;
        }
        let erased = self.canvas.piece.set_layer_pixels(pixels);
        if erased && let Some(name) = self.hand_name() {
            self.commitment = Some(Commitment::CutOut(name));
        }
        self.status = if erased {
            "Cut out the subject: the rest of the picture in hand erased for good."
        } else {
            "The picture in hand is its subject already: nothing erased."
        }
        .to_owned();
        erased
    }

    /// A press ended: a cut-out that came back during it lands now.
    fn settle_cut(&mut self) {
        if let Some(cutout) = self.landed.take() {
            self.cut_lands(cutout);
        }
    }

    /// The feather sheet's Feather: the selection feathered by `radius`
    /// canvas pixels, which the sheet offers next time.
    fn feather_by(&mut self, radius: f32) -> bool {
        self.canvas.feather = radius.round().clamp(1.0, 100.0);
        self.select(SelectKey::Feather)
    }

    /// Every tool that takes a tip has the one `brushes` keeps for it
    /// ([205]), and that brush's spacing, flow and dynamics ([286]): its
    /// preset, or the session's tweak of it ([398]).
    fn apply_tips(&mut self) {
        for tool in Tool::ALL.into_iter().filter(|tool| tool.kind().takes_tip()) {
            self.canvas.set_tip(tool, self.brushes.tip(tool.kind()));
        }
        self.apply_dynamics();
    }

    /// Every tool that takes a tip has its brush's spacing, flow and
    /// dynamics, as the session has them now ([398]).
    fn apply_dynamics(&mut self) {
        for tool in Tool::ALL.into_iter().filter(|tool| tool.kind().takes_tip()) {
            self.brushes.apply(tool.kind(), self.canvas.settings_of_mut(tool));
        }
    }

    /// A read of the installed brushes landed: the Brushes menu shows
    /// them, and a tool whose tip has gone is Round again.
    fn land_brushes(&mut self, found: Vec<brushes::Found>) {
        self.brushes.reading = false;
        self.brushes.land(found);
        self.apply_tips();
    }

    /// The Brushes menu's entry `index` (0 Round) is the tip of the tool
    /// in hand, kept in `promise.json`. True if it changed anything.
    fn choose_tip(&mut self, index: usize) -> bool {
        match self.brushes.choose(self.canvas.tool().kind(), index) {
            Ok(true) => {
                self.apply_tips();
                true
            }
            Ok(false) => false,
            Err(e) => {
                self.apply_tips();
                self.status = format!("Couldn't keep the brush: {e}");
                true
            }
        }
    }

    /// Spacing or one of the brush settings panel's let go: the tool in
    /// hand's spacing, flow and dynamics are its brush's for the rest of
    /// the session ([398]), every tool with that brush taking them. Never
    /// written: not to the brush, not to `promise.json`. True if the
    /// brush is now tweaked.
    fn keep_brush(&mut self) -> bool {
        let (tool, settings) = (self.canvas.tool().kind(), self.canvas.settings());
        self.brushes.keep(tool, &settings);
        self.apply_dynamics();
        self.brushes.tweaked(tool)
    }

    /// The brush settings panel's Back to preset ([398]): the tool in
    /// hand's brush loses the session's tweak, and every tool with it
    /// has its preset again. True if there was one.
    fn brush_to_preset(&mut self) -> bool {
        let reset = self.brushes.reset(self.canvas.tool().kind());
        if reset {
            self.apply_dynamics();
        }
        reset
    }

    /// What the key dispatcher needs to know of the studio.
    fn context(&self, sheet: bool, settings: bool, dragging: bool) -> Context {
        Context {
            sheet,
            settings,
            // Every brush, and Quick, a brush that selects, has a size.
            brush: self.canvas.tool().kind().sized(),
            pressing: self.canvas.abandonable(),
            dragging,
            adjusting: self.adjusting.is_some(),
            effect_sheet: self.sheet.is_some(),
            // The window's to say, as `dragging` is.
            feather_sheet: false,
            size_sheet: false,
            tracing: self.canvas.tracing(),
            anchoring: self.canvas.anchoring(),
            selected: self.canvas.selection().is_some(),
            placed: self.canvas.placed(),
        }
    }

    /// What ADJUST works on: the picture in hand, or the ground.
    fn adjusts(&self) -> &'static str {
        if self.in_hand() { "the picture in hand" } else { "the ground" }
    }

    /// An ADJUST strip pushed ([207], [236]): the current layer (the picture in
    /// hand, or the ground) through them, live, as Z's. Nothing while a
    /// press or an Image sheet is under way, or once the drag was backed
    /// out of. True if anything changed.
    ///
    /// A drag that begins with a selection reaches only inside it ([208]):
    /// each change is baked from the pixels as the drag found them, inside
    /// the selection (`adjusted_within`), so what shows is what the release
    /// leaves.
    fn adjust_live(&mut self, adjust: Adjust) -> bool {
        if self.backed_out || self.sheet.is_some() || self.canvas.pressing() {
            return false;
        }
        self.pushed = adjust;
        if self.adjusting.is_none() {
            self.adjusting = Some(self.canvas.piece.unsaved);
            if self.canvas.selection().is_some() {
                self.adjust_held = self.canvas.piece.layer().map(|layer| layer.pixels().clone());
            }
        }
        if let Some(held) = &self.adjust_held {
            let Some(layer) = self.canvas.piece.layer() else { return false };
            let pixels = adjusted_within(held, (layer.props.x, layer.props.y), self.canvas.selection(), adjust);
            return self.canvas.piece.set_layer_pixels(pixels);
        }
        self.canvas.piece.adjust_layer(adjust)
    }

    /// An ADJUST strip let go: the change baked into the pixels for good
    /// by Z's Rasterise, so the layer has no adjustment left and the
    /// pushes are 0 again. A drag backed out of bakes nothing. True if it
    /// baked.
    fn adjust_let_go(&mut self) -> bool {
        if std::mem::take(&mut self.backed_out) || self.adjusting.take().is_none() {
            return false;
        }
        self.confirm_new = false;
        // Inside a selection the drag baked as it went.
        if let Some(held) = self.adjust_held.take() {
            let baked = self.canvas.piece.layer().is_some_and(|layer| *layer.pixels() != held);
            if baked {
                self.status = format!("Adjusted what's selected of {} for good.", self.adjusts());
                self.baked(true);
            }
            return baked;
        }
        self.canvas.piece.settle_props();
        let baked = self.canvas.rasterise();
        if baked {
            self.status = format!("Adjusted {} for good.", self.adjusts());
            self.baked(false);
        }
        baked
    }

    /// An ADJUST push was baked into the current layer (`within` a
    /// selection): the commitment line names it.
    fn baked(&mut self, within: bool) {
        let push = std::mem::take(&mut self.pushed);
        self.commitment = Some(Commitment::Baked { push, into: self.target(), within });
    }

    /// Esc during an ADJUST drag: the layer as it was before it, and the
    /// rest of the drag does nothing.
    fn back_out_adjust(&mut self) {
        let Some(unsaved) = self.adjusting.take() else { return };
        match self.adjust_held.take() {
            Some(held) => {
                self.canvas.piece.set_layer_pixels(held);
            }
            None => {
                self.canvas.piece.adjust_layer(Adjust::default());
            }
        }
        self.canvas.piece.settle_props();
        self.canvas.piece.unsaved = unsaved;
        self.backed_out = true;
        self.pushed = Adjust::default();
        self.status = "Backed out: nothing adjusted.".to_owned();
    }

    /// An ADJUST drag still under way when something commits or replaces
    /// what it works on: baked now, as its release would, and the rest of
    /// the drag does nothing.
    fn settle_adjust(&mut self) {
        if self.adjusting.take().is_some() {
            // Inside a selection it's baked already.
            let within = self.adjust_held.is_some();
            let baked = match self.adjust_held.take() {
                Some(held) => self.canvas.piece.layer().is_some_and(|layer| *layer.pixels() != held),
                None => {
                    self.canvas.piece.settle_props();
                    self.canvas.rasterise()
                }
            };
            if baked {
                self.baked(within);
            }
            self.backed_out = true;
        }
    }

    /// The open Image sheet's name, as the status line says it.
    fn sheet_title(&self) -> &'static str {
        self.sheet.as_ref().map_or("", |sheet| effects::title(sheet.effect))
    }

    /// Image ▸ Blur…, Noise… or Hue/Saturation… ([207]): the picture in
    /// hand committed (a chance to commit, `apps/promise.md` §2), then the
    /// kind's sheet, its first settings previewed on the ground at once, a
    /// grain seeded by `seed`. Not during a press, or while a picture is
    /// being read (it would land on the preview). True if it opened.
    fn open_effect(&mut self, whole: Whole, seed: u32) -> bool {
        if self.canvas.pressing() || self.sheet.is_some() {
            return false;
        }
        self.confirm_new = false;
        let effect = whole.effect(seed);
        let title = effects::title(effect);
        if self.importing {
            self.status = format!("A picture is still being read: {title} once it lands.");
            return false;
        }
        let committed = self.commit();
        let Some(ground) = self.canvas.piece.layer() else { return false };
        self.sheet = Some(Sheet { effect, held: ground.pixels().clone(), unsaved: self.canvas.piece.unsaved });
        self.preview_effect(effect);
        let first = if committed { "Committed to the ground. " } else { "" };
        // With a selection it reaches only inside it ([208]), as the brushes do.
        let over = if self.canvas.selection().is_some() { "inside the selection" } else { "over the whole canvas" };
        self.status = format!("{first}{title} {over}: Apply bakes it into the ground.");
        true
    }

    /// The sheet's settings moved: the ground is the held pixels through
    /// `effect`, baked as Apply will leave it (`Canvas::bake_effect`). True
    /// if the ground changed.
    fn preview_effect(&mut self, effect: Effect) -> bool {
        let Some(sheet) = &mut self.sheet else { return false };
        sheet.effect = effect;
        let held = sheet.held.clone();
        let restored = self.canvas.piece.set_layer_pixels(held);
        self.canvas.bake_effect(effect) || restored
    }

    /// The sheet's sliders read `values` (`effects::values`'s order).
    fn effect_values(&mut self, values: [f32; 3]) -> bool {
        let Some(sheet) = &self.sheet else { return false };
        let effect = effects::with_values(sheet.effect, values);
        effect != sheet.effect && self.preview_effect(effect)
    }

    /// Apply (or Enter): the effect previewed stays in the ground, for
    /// good; one that changes nothing leaves the piece as it was. True if
    /// it changed the ground.
    fn apply_effect(&mut self) -> bool {
        let Some(sheet) = self.sheet.take() else { return false };
        let title = effects::title(sheet.effect);
        let applied = !sheet.effect.is_none();
        if applied {
            self.status = format!("{title} applied to the ground.");
            self.commitment = Some(Commitment::Applied(title));
        } else {
            self.canvas.piece.unsaved = sheet.unsaved;
            self.status = format!("{title} changed nothing.");
        }
        applied
    }

    /// Cancel (or Esc): the ground's pixels as the sheet found them. The
    /// picture in hand stays committed: the command committed it first.
    fn cancel_effect(&mut self) {
        let Some(sheet) = self.sheet.take() else { return };
        self.canvas.piece.set_layer_pixels(sheet.held);
        self.canvas.piece.unsaved = sheet.unsaved;
        self.status = format!("{} cancelled: the ground is as it was.", effects::title(sheet.effect));
    }

    /// A menu item, by its id (`menus`): a key's action does what the key
    /// does, so the two can't drift. What's left for the window comes back.
    fn menu(&mut self, id: &str) -> Then {
        use menus::Item;
        // An Image sheet is modal: Apply or Cancel first.
        if self.sheet.is_some() {
            return Then::Nothing;
        }
        match menus::item(id) {
            Some(Item::Key(action)) => self.key(action),
            Some(Item::New) => {
                if self.new_piece() {
                    Then::SizeSheet(true)
                } else {
                    Then::Show
                }
            }
            Some(Item::Settings) => Then::Settings,
            Some(Item::Recent(index)) => self.open_recent(index),
            Some(Item::ClearRecent) => {
                if let Err(e) = self.recent.clear() {
                    self.status = format!("Couldn't clear Open recent: {e}");
                }
                Then::ShowRecent
            }
            Some(Item::PasteHere) => self.paste_at(Some(self.menu_point)),
            Some(Item::Effect(whole)) => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.subsec_nanos());
                if self.open_effect(whole, seed) { Then::EffectSheet } else { Then::Show }
            }
            None => Then::Nothing,
        }
    }

    /// File ▸ Open recent's entry `index` ([484]): the piece lands in hand
    /// flattened, as Promise opened on it would (`open_picture`), never
    /// reopened as the piece. Not while a picture is being read; one that
    /// has gone since the menu opened says so, and drops out.
    fn open_recent(&mut self, index: usize) -> Then {
        if self.importing {
            return Then::Nothing;
        }
        match recent_file(self, index) {
            Some(path) => Then::OpenRecent(path),
            None => {
                self.status = "That piece isn't there any more.".to_owned();
                Then::ShowRecent
            }
        }
    }

    /// The settings panel's row `row` shown or hidden on the bar: kept in
    /// `promise.json` at once.
    fn toggle_tool_row(&mut self, row: usize) -> bool {
        let Some(&tool) = self.toolbar.order().get(row) else { return false };
        let done = self.toolbar.toggle(row);
        let name = tool.name();
        self.status = match done {
            Ok(false) => return false,
            Ok(true) if self.toolbar.is_shown(tool) => format!("{name} is back on the tool bar."),
            Ok(true) => format!("Took {name} off the tool bar: {} still picks it up.", tool.key()),
            Err(e) => format!("Couldn't keep the tool bar: {e}"),
        };
        true
    }

    /// A row dragged from `from` to `to` in the settings panel: its tool
    /// moves there on the bar, kept in `promise.json` at once.
    fn move_tool_row(&mut self, from: usize, to: usize) -> bool {
        let Some(&tool) = self.toolbar.order().get(from) else { return false };
        let count = self.toolbar.order().len();
        self.status = match self.toolbar.move_tool(from, to) {
            Ok(false) => return false,
            Ok(true) => format!("Moved {} to {} of {count} on the tool bar.", tool.name(), to + 1),
            Err(e) => format!("Couldn't keep the tool bar: {e}"),
        };
        true
    }

    /// Reset: the tool bar in its default order, every tool shown.
    fn reset_toolbar(&mut self) {
        self.status = match self.toolbar.reset() {
            Ok(()) => "The tool bar is back to every tool, in the default order.".to_owned(),
            Err(e) => format!("Couldn't keep the tool bar: {e}"),
        };
    }

    /// Export as PNG (Z's [127]): the picture in hand committed first, as
    /// Save commits, then what the worker needs to write the whole canvas,
    /// flattened, at `stamp`, named after the piece (`untitled` until it's
    /// saved). A copy of the piece goes, and the worker flattens it. Not
    /// during a press or another export.
    fn export(&mut self, stamp: String) -> Option<export::Job> {
        if self.exporting || self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        self.commit();
        let piece = &self.canvas.piece;
        let name = piece
            .saved_to
            .as_ref()
            .and_then(|path| path.file_stem())
            .map_or_else(|| UNTITLED.to_owned(), |stem| export::stem_or(&stem.to_string_lossy(), UNTITLED));
        let what = export::What::Canvas(piece.doc.clone());
        self.export_to(what, name, stamp)
    }

    /// Export picture as PNG ([224], Z's Export layer as PNG, [91]): what
    /// the worker needs to write what's selected of the picture in hand,
    /// or all of it, trimmed to what shows, with alpha, at `stamp`, named
    /// after the picture. Nothing is committed: the picture stays in hand.
    /// An ADJUST drag under way is baked first, so the file is what shows.
    /// Nothing in hand, or nothing of it showing, says so and writes
    /// nothing. Not during a press or another export.
    fn export_picture(&mut self, stamp: String) -> Option<export::Job> {
        if self.exporting || self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        if !self.in_hand() {
            self.status = "Nothing in hand to export.".to_owned();
            return None;
        }
        self.settle_adjust();
        let name = export::stem(&self.canvas.piece.layer()?.props.name);
        let Some(pixels) = self.canvas.part() else {
            self.status = if self.canvas.selection().is_some() {
                "Nothing of the picture in hand shows in the selection: nothing exported.".to_owned()
            } else {
                "Nothing of the picture in hand shows: nothing exported.".to_owned()
            };
            return None;
        };
        self.export_to(export::What::Part(pixels), name, stamp)
    }

    /// Either export's job, bound for the output folder; with no home
    /// folder, says so.
    fn export_to(&mut self, what: export::What, name: String, stamp: String) -> Option<export::Job> {
        let Some(io) = &mut self.io else {
            self.status = "No home folder to export to.".to_owned();
            return None;
        };
        // The output folder as set, made if it's missing: never the home
        // folder `AppIo::output` falls back to for a save dialog. Unlinked,
        // it's Home, where Save opens too.
        io.refresh();
        let folder = io.export_folder();
        self.exporting = true;
        self.status = format!("Exporting {name}…");
        Some(export::Job { what, folder, name, stamp })
    }

    /// Save wrote the piece to `path` ([237]): the commitment line names
    /// the file. Called by `studio_glue!`'s save.
    fn saved(&mut self, path: &Path) {
        let file = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        self.commitment = Some(Commitment::Saved(file));
    }

    /// An export finished: the status line names the file.
    fn exported(&mut self, result: Result<PathBuf, String>) {
        self.exporting = false;
        self.status = match result {
            Ok(path) => {
                format!("Exported {}", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()))
            }
            Err(e) => format!("Couldn't export: {e}"),
        };
    }

    /// Does what a key asks, as far as the studio can, and says what's left
    /// for the window. The keys that reach a tool only choose it, size it
    /// or back out of it; H and Shift + H flip the picture in hand, as
    /// Z's do ([206]).
    fn key(&mut self, action: Action) -> Then {
        match action {
            Action::Swallow => Then::Nothing,
            Action::OpenSheet => Then::Sheet(true),
            Action::CloseSheet => Then::Sheet(false),
            Action::CloseSettings => Then::CloseSettings,
            Action::MenuBar => Then::MenuBar,
            Action::CancelDrag => Then::CancelDrag,
            Action::BackOutAdjust => {
                self.back_out_adjust();
                Then::Show
            }
            Action::ApplyEffect => {
                self.apply_effect();
                Then::Show
            }
            Action::CancelEffect => {
                self.cancel_effect();
                Then::Show
            }
            Action::CloseFeatherSheet => Then::FeatherSheet(false),
            Action::CloseSizeSheet => Then::SizeSheet(false),
            // Shift + F6 and Select ▸ Feather… ask for the radius first, as
            // Z's do.
            Action::Canvas(CanvasKey::Select(SelectKey::Feather)) if self.canvas.selection().is_some() => {
                if self.canvas.pressing() { Then::Nothing } else { Then::FeatherSheet(true) }
            }
            Action::Canvas(CanvasKey::Select(key)) => {
                self.select(key);
                Then::Show
            }
            Action::Select { back } => {
                if self.key_select(back) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Cut => {
                self.cut();
                Then::Show
            }
            Action::Paste => self.paste_at(None),
            // Cut out subject copies the picture in hand as it is: a drag
            // lands first.
            Action::CutOut if self.canvas.pressing() => Then::Nothing,
            Action::CutOut => Then::CutOut,
            Action::Canvas(key) => {
                if self.canvas.key(key) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Tool(tool) => {
                if self.choose_tool(tool) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Commit => {
                self.enter();
                Then::Show
            }
            Action::ThrowAway => {
                self.throw_away();
                Then::Show
            }
            Action::Flip { across } => {
                self.flip(across);
                Then::Show
            }
            Action::Import => Then::Import,
            // Save and Export commit first, and a commit waits for the press
            // to be let go (a warp or a resize being dragged also has its
            // preview standing in the layer): they wait for the release.
            Action::Save | Action::Export | Action::ExportPicture if self.canvas.pressing() => Then::Nothing,
            Action::Save => Then::Save,
            Action::Export => Then::Export,
            Action::ExportPicture => Then::ExportPicture,
        }
    }

    /// Draws a picture from the input folder as `io.json` has it now (read
    /// again if it changed), or from `~/Zyme` if that folder is
    /// missing. What it says goes on the status line: an empty folder, or
    /// the fallback.
    fn draw(&mut self) -> Result<Option<zyme_io::Drawn>, String> {
        let Some(io) = &mut self.io else { return Err("no home folder to draw from".to_owned()) };
        io.refresh();
        let Some(input) = io.input() else { return Err("no input folder".to_owned()) };
        let drawn = self
            .draw
            .draw(&input.folder, &io.config().skipped())
            .map_err(|e| format!("can't read {}: {e}", pretty(&input.folder)))?;
        self.status = match (&drawn, &input.missing) {
            (None, None) => format!("Nothing to import: put pictures in {}.", pretty(&input.folder)),
            (None, Some(missing)) => {
                format!("Nothing to import: {} is missing, and {} is empty.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), Some(missing)) => {
                format!("{} is missing: drawing from {}.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), None) => String::new(),
        };
        Ok(drawn)
    }

    /// New, as Z's: on an unsaved piece the first press only warns;
    /// otherwise it's time to ask for the size. True when the size sheet
    /// should open.
    fn new_piece(&mut self) -> bool {
        if self.canvas.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return false;
        }
        true
    }

    /// The size sheet made a new piece `size` ([223]): the old one ends, a
    /// clear ground the new size is laid, the camera fits it, and New
    /// offers this size next time, kept in `canvas.json` with Z's. The size is the
    /// piece's for good: there's no Canvas size.
    fn make_new(&mut self, size: (u32, u32)) {
        self.canvas.clear(size);
        lay_ground(&mut self.canvas);
        self.hand_changed();
        self.hands += 1;
        self.confirm_new = false;
        self.blank = true;
        self.commitment = None;
        self.status = match self.sizes.remember(size) {
            Ok(()) => String::new(),
            Err(e) => format!("Couldn't remember the size: {e}"),
        };
    }
}

/// ADJUST's `adjust` inside a selection ([208]): `held`, a layer's pixels
/// with their corner at `at` on the canvas, through the adjustment where
/// `selection` selects them (all of it with none) and as they were
/// elsewhere, by Z's own maths (`Layer::apply_adjust`, as Rasterise bakes
/// it). Only what lies in the selection's bounds is adjusted.
fn adjusted_within(held: &RgbaImage, at: (i32, i32), selection: Option<&Selection>, adjust: Adjust) -> RgbaImage {
    let (width, height) = held.dimensions();
    let whole = Rect::sized(at.0, at.1, width, height);
    let area = selection.map_or(whole, Selection::bounds);
    let (x0, y0) = (area.x0.max(whole.x0), area.y0.max(whole.y0));
    let (x1, y1) = (area.x1.min(whole.x1), area.y1.min(whole.y1));
    let mut out = held.clone();
    if x0 >= x1 || y0 >= y1 {
        return out;
    }
    let (lx, ly) = ((x0 - at.0) as u32, (y0 - at.1) as u32);
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    let part = image::imageops::crop_imm(held, lx, ly, w, h).to_image();
    let mut layer = Layer::new(String::new(), part.clone());
    layer.props.adjust = adjust.clamped();
    layer.apply_adjust();
    let mut adjusted = layer.pixels().clone();
    if let Some(selection) = selection {
        selection::confine(&mut adjusted, &part, (x0, y0), selection, Rect::sized(0, 0, w, h));
    }
    image::imageops::replace(&mut out, &adjusted, i64::from(lx), i64::from(ly));
    out
}

/// A new piece's ground: one clear layer the canvas's size, worked on while
/// nothing's in hand. Laid straight into the document, so the piece isn't
/// unsaved for it.
fn lay_ground(canvas: &mut Canvas<Tool>) {
    let (width, height) = canvas.piece.size();
    canvas.piece.doc.layers.push(Layer::new(GROUND, RgbaImage::new(width, height)));
    canvas.piece.choose(0);
}

/// Save commits the picture in hand first (`apps/promise.md` §2), so the
/// piece is written as one flattened layer, the ground; it asks for a name
/// in the output folder the first time and saves in place after. There's
/// no Save As. `then` runs once the piece is safely written (the close
/// sheet's Save closes the window after it). Not during a press.
fn save_piece(app: &App, studio: &Rc<RefCell<Studio>>, then: impl FnOnce(&App) + 'static) {
    {
        let mut s = studio.borrow_mut();
        if s.canvas.pressing() {
            return;
        }
        if s.commit() {
            redraw(app, &mut s.canvas);
            show(app, &s);
        }
    }
    save_then(app, studio, false, then);
}

/// Export as PNG, or Export picture as PNG (`picture`, [224]): the
/// commit (Export as PNG's only) and the copy of the piece, or the cut of
/// the picture in hand, on the UI thread; the flattening, encoding and
/// writing on a thread of their own.
fn export_png(app: &App, studio: &Rc<RefCell<Studio>>, picture: bool) {
    let job = {
        let mut s = studio.borrow_mut();
        let stamp = zyme_io::stamp_now();
        let job = if picture { s.export_picture(stamp) } else { s.export(stamp) };
        redraw(app, &mut s.canvas);
        show(app, &s);
        let Some(job) = job else { return };
        job
    };
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(job.run());
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let result = receive.await.unwrap_or_else(|_| Err("the writer stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.exported(result);
        show(&app, &s);
    });
}

/// A size as the sheet offers it: its name and its sides as the fields
/// write them.
fn size_row(name: &str, (width, height): (u32, u32)) -> SizePreset {
    SizePreset { name: name.into(), width: width.to_string().into(), height: height.to_string().into() }
}

/// Opens New's size sheet ([223]) at the size last made from New in
/// Promise or Z, offering the recent ones beside it ([248]), as Z's.
fn open_size_sheet(app: &App, studio: &Studio) {
    let recent = studio.sizes.recent();
    let (width, height) = recent.first().copied().unwrap_or(size::DEFAULT);
    let rows: Vec<SizePreset> = recent.iter().map(|&size| size_row(&size::label(size), size)).collect();
    app.set_size_recent(ModelRc::new(VecModel::from(rows)));
    app.set_size_width(width.to_string().into());
    app.set_size_height(height.to_string().into());
    app.set_size_note(SharedString::new());
    app.set_size_open(true);
}

/// What's left for the window after a key or a menu item: a picture to
/// read, a dialog, a sheet or panel to open or close. Runs with the studio
/// free, since most of these borrow it again.
fn follow(app: &App, studio: &Rc<RefCell<Studio>>, then: Then) {
    match then {
        Then::Import => import(app, studio),
        Then::Save => save_piece(app, studio, |_| {}),
        Then::Export => export_png(app, studio, false),
        Then::ExportPicture => export_png(app, studio, true),
        Then::Sheet(open) => app.set_keys_open(open),
        Then::Settings => app.set_settings_open(!app.get_settings_open()),
        Then::CloseSettings => app.set_settings_open(false),
        Then::MenuBar => app.invoke_open_menus(),
        Then::CancelDrag => {
            app.set_tool_drag_row(-1);
            app.set_tool_drag_to(-1);
        }
        Then::EffectSheet => show_effect(app, &studio.borrow()),
        Then::FeatherSheet(open) => {
            if open {
                app.set_feather(studio.borrow().canvas.feather);
                app.set_feather_open(true);
            } else {
                app.invoke_close_feather_sheet();
            }
        }
        Then::SizeSheet(true) => open_size_sheet(app, &studio.borrow()),
        Then::SizeSheet(false) => app.invoke_close_size_sheet(),
        Then::CutOut => cut_out(app, studio),
        Then::Paste(paths, at) => land_files(app, studio, paths, at, "pasted"),
        Then::OpenRecent(path) => open_picture(app, studio, path),
        Then::ShowRecent => {
            let mut s = studio.borrow_mut();
            show_recent(app, &mut s);
            show(app, &s);
        }
        Then::Show | Then::Nothing => {}
    }
}

/// Closing the window (its close button, or the session's Power off and
/// Restart asking every window to close, `core/shell.md`), as Z's ([151]):
/// a saved piece just closes; an unsaved one keeps the window and opens the
/// close sheet, whose Save commits and closes once the piece is written and
/// Don't save closes.
fn wire_closing(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.window().on_close_requested(move || {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
            // An Image sheet open is cancelled: the ground as it found it.
            {
                let mut s = studio.borrow_mut();
                if s.sheet.is_some() {
                    s.cancel_effect();
                    redraw(&app, &mut s.canvas);
                    show(&app, &s);
                }
            }
            if studio.borrow().canvas.piece.unsaved {
                app.set_closing_open(true);
                slint::CloseRequestResponse::KeepWindowShown
            } else {
                slint::CloseRequestResponse::HideWindow
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_closing_save(move || {
            let Some(app) = weak.upgrade() else { return };
            save_piece(&app, &studio, |_| close_now());
        });
    }
    app.on_closing_discard(close_now);
}

/// Ends Promise: its one window's `run` returns.
fn close_now() {
    if let Err(e) = slint::quit_event_loop() {
        eprintln!("zyme-promise: couldn't close: {e}");
    }
}

/// The settings panel's TOOLBAR list: every tool, in the bar's order.
fn show_toolbar(app: &App, toolbar: &Toolbar) {
    let rows: Vec<ToolbarRow> = toolbar
        .order()
        .iter()
        .map(|&tool| ToolbarRow { name: tool.name().into(), key: tool.key().into(), shown: toolbar.is_shown(tool) })
        .collect();
    app.set_toolbar_rows(ModelRc::new(VecModel::from(rows)));
}

/// Puts everything but the canvas on screen.
fn show(app: &App, studio: &Studio) {
    // The tools on the bar, in the settings' order; a hidden one in hand
    // (taken up by its key) isn't on it.
    let tools: Vec<ToolButton> = studio
        .toolbar
        .shown()
        .map(|tool| ToolButton {
            index: tool.index(),
            name: tool.name().into(),
            key: tool.key().into(),
            active: tool == studio.canvas.tool().slot(),
            docs: tool.docs().into(),
            hint: tool.hint().into(),
        })
        .collect();
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    app.set_tool_name(studio.canvas.tool().name().into());
    show_tool(app, &studio.canvas);
    show_select(app, studio);
    show_shapes(app, studio);
    app.set_blur(studio.canvas.tool() == Tool::Blur);
    let settings = studio.canvas.settings();
    app.set_softness(settings.softness);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);
    show_tips(app, studio);

    app.set_can_import(!studio.importing);
    app.set_can_paste(studio.files_pastable);
    let piece = &studio.canvas.piece;
    app.set_file_name(
        piece
            .saved_to
            .as_ref()
            .and_then(|path| path.file_name())
            .map_or_else(|| "Untitled".to_owned(), |name| name.to_string_lossy().into_owned())
            .into(),
    );
    app.set_unsaved(piece.unsaved);

    // The picture in hand, over the ground: its name, blend and opacity.
    let hand = studio.canvas.piece.doc.layers.get(1);
    app.set_in_hand(hand.is_some());
    app.set_hand_name(hand.map_or("", |layer| layer.props.name.as_str()).into());
    app.set_blend(hand.and_then(|layer| BLENDS.iter().position(|&b| b == layer.props.blend)).map_or(-1, |i| i as i32));
    app.set_hand_opacity(hand.map_or(100.0, |layer| (layer.props.opacity * 100.0).round()));
    // ADJUST: what it works on, and at rest every push at 0, since a
    // release bakes ([207]). A push backed out of or baked early puts its
    // strip at rest at once, with no number, until it's let go ([236]).
    app.set_adjusts_hand(hand.is_some());
    if studio.backed_out {
        app.invoke_stop_adjust();
    }
    if studio.adjusting.is_none() {
        app.set_adjust_hue(0.0);
        app.set_adjust_saturation(0.0);
        app.set_adjust_lightness(0.0);
        app.set_adjust_brightness(0.0);
        app.set_adjust_contrast(0.0);
    }
    app.set_effect_open(studio.sheet.is_some());
    show_lattice(app, &studio.canvas);
    show_grips(app, &studio.canvas);
    app.set_status(studio.status.as_str().into());
    app.set_commitment(studio.commitment.as_ref().map(Commitment::line).unwrap_or_default().into());
    show_folders(app, studio);
}

/// Select's part of the options bar ([208], Z's): the dropdown of its kinds
/// and the one in hand, the mode, the kind's own options and its line; and
/// whether anything is selected, and a cut-out is under way.
fn show_select(app: &App, studio: &Studio) {
    let in_hand = studio.member();
    let members: Vec<ZFlyoutItem> = select::MEMBERS
        .into_iter()
        .map(|member| ZFlyoutItem {
            id: member.id().into(),
            glyph: member.glyph().into(),
            name: member.name().into(),
            key: SharedString::new(),
            active: in_hand == Some(member),
        })
        .collect();
    app.set_select_members(ModelRc::new(VecModel::from(members)));
    app.set_select_face(studio.last_member.id().into());
    app.set_select_kind(in_hand.map_or("", Member::name).into());
    let canvas = &studio.canvas;
    app.set_has_selection(canvas.selection().is_some());
    app.set_cutting(studio.cutting.is_some());
    app.set_combine(COMBINES.iter().position(|&how| how == canvas.combine).map_or(0, |i| i as i32));
    let kind = canvas.tool().kind();
    app.set_quick(kind == Kind::Quick);
    let trace = canvas.lasso.trace;
    app.set_polygon(kind == Kind::Lasso && trace == Trace::Polygon);
    app.set_magnetic(kind == Kind::Lasso && trace == Trace::Magnetic);
    app.set_magnet_width(canvas.lasso.magnet.width);
    app.set_contrast(f32::from(canvas.lasso.magnet.contrast));
    let (finish, tolerance) = match kind {
        Kind::Lasso => (canvas.lasso.finish, 0),
        Kind::Quick => (canvas.quick.finish, canvas.quick.tolerance),
        Kind::Wand => (canvas.wand.finish, canvas.wand.tolerance),
        _ => (canvas.marquee.finish, 0),
    };
    app.set_edge_feather(finish.feather);
    app.set_anti_alias(finish.anti_alias);
    app.set_region(matches!(kind, Kind::Quick | Kind::Wand));
    app.set_wand(kind == Kind::Wand);
    app.set_tolerance(f32::from(tolerance));
    app.set_contiguous(canvas.wand.contiguous);
    app.set_selector_hint(selector_hint(kind, trace).into());
}

/// Shape's part of the options bar ([225], Z's): its picker's shapes and
/// the one chosen, the threshold and softness for Shape from layer
/// brightness, and the library's folder.
fn show_shapes(app: &App, studio: &Studio) {
    app.set_shape(studio.canvas.tool() == Tool::Shape);
    let chosen = studio.shapes.chosen();
    let tiles: Vec<ShapeTile> = studio
        .shapes
        .entries()
        .enumerate()
        .map(|(index, entry)| ShapeTile {
            thumb: entry.thumb.clone(),
            name: entry.stencil.name.as_str().into(),
            active: index == chosen,
        })
        .collect();
    app.set_shape_tiles(ModelRc::new(VecModel::from(tiles)));
    app.set_shape_name(studio.shapes.entries().nth(chosen).map_or("Shape", |entry| entry.stencil.name.as_str()).into());
    app.set_threshold(studio.threshold);
    app.set_shape_softness(studio.shape_softness);
    app.set_shapes_folder(studio.shapes.dir().map(pretty).unwrap_or_else(|| "no home folder".to_owned()).into());
}

/// The selection tool in hand's line in the options bar, Z's: how its press
/// and its modifiers work.
fn selector_hint(tool: Kind, trace: Trace) -> String {
    match tool {
        Kind::Shape => format!(
            "Drag out a shape (Shift keeps its aspect). Drag inside to move it, a handle to scale it, the knob to turn it (Shift snaps). Enter selects it as the mode says; Shift + Enter adds, {MOD} + Enter subtracts, both intersect. Esc drops it."
        ),
        Kind::Lasso if trace == Trace::Magnetic => format!(
            "Click on an edge, then move along it: the outline snaps to the strongest edge within the width, anchoring as it goes. Click to anchor, Backspace takes the last anchor off; click the start, or Enter, to close. Esc cancels. Shift adds, {MOD} subtracts, both intersect."
        ),
        Kind::Quick => format!(
            "Paint over what to take: it grows over like colour and stops at strong edges. It adds; {MOD} subtracts. [ ] or Shift + drag sizes it."
        ),
        Kind::Wand => {
            format!("Click to select by colour from what's worked on. Shift adds, {MOD} subtracts, both intersect.")
        }
        _ => {
            let polygon = tool == Kind::Lasso && trace == Trace::Polygon;
            let close = if polygon {
                "Click each corner; click the first, or Enter, to close. Backspace takes the last corner off; Esc cancels. "
            } else {
                ""
            };
            format!("{close}Shift adds, {MOD} subtracts, both intersect; a click deselects.")
        }
    }
}

/// Cut out subject ([208]): the picture in hand is copied on the UI thread
/// and the model runs on a thread of its own (`zyme_matte::subject`, Z's).
/// Its download line, if it has to fetch its weights, and then its result
/// come back to the status line and the pixels; the window carries on.
fn cut_out(app: &App, studio: &Rc<RefCell<Studio>>) {
    let (job, hand) = {
        let mut s = studio.borrow_mut();
        let job = s.cut_out();
        show(app, &s);
        let Some(job) = job else { return };
        (job, s.hands)
    };
    let id = job.id;
    let (send_notice, notice) = oneshot::channel::<String>();
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let done = job.run(|image| {
            let matte = subject::matte(|line| {
                let _ = send_notice.send(line.to_owned());
            })?;
            matte.mask(image).map_err(subject::readable)
        });
        let _ = send.send(done);
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        // The notice's sender goes when the model is loaded, sent or not.
        if let Ok(line) = notice.await
            && let Some(app) = app.upgrade()
        {
            let mut s = studio.borrow_mut();
            s.cut_notice(id, &line);
            show(&app, &s);
        }
        let done = receive.await.unwrap_or_else(|_| subject::Done {
            id,
            canvas: (0, 0),
            result: Err("the cutter stopped".to_owned()),
        });
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        if s.cut_done(done, hand) {
            redraw(&app, &mut s.canvas);
        }
        show(&app, &s);
    });
}

/// Shape's picker ([225], Z's): a shape chosen, and a new one made from
/// the layer's alpha or brightness or from the selection, in
/// `shapes::Source::ALL`'s order.
fn wire_shapes(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_shape_chosen(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_shape(index) {
                redraw(&app, &mut s.canvas);
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_shape_from(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&source) = usize::try_from(index).ok().and_then(|i| shapes::Source::ALL.get(i)) else { return };
            let mut s = studio.borrow_mut();
            s.shape_from(source);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
        });
    }
}

/// Select's dropdown, the mode buttons and the feather sheet ([208]).
fn wire_select(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_select_chosen(move |id| {
            let (Some(app), Some(member)) = (weak.upgrade(), Member::from_id(&id)) else { return };
            let mut s = studio.borrow_mut();
            if s.pick(member) {
                redraw(&app, &mut s.canvas);
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_combine_chosen(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_combine(index) {
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_feather_accepted(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.feather_by(app.get_feather());
            app.set_feather(s.canvas.feather);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
        });
    }
}

/// An Image sheet just opened ([207]): its kind, its name and its first
/// settings, into the window's sliders.
fn show_effect(app: &App, studio: &Studio) {
    let Some(sheet) = &studio.sheet else { return };
    app.set_effect_kind(effects::kind(sheet.effect));
    app.set_effect_title(effects::title(sheet.effect).into());
    let [a, b, c] = effects::values(sheet.effect);
    app.set_effect_a(a);
    app.set_effect_b(b);
    app.set_effect_c(c);
}

/// ADJUST's jog strips ([236]) and the Image sheet's sliders ([207]).
fn wire_adjust(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_adjust_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let adjust = Adjust {
                hue: app.get_adjust_hue(),
                saturation: app.get_adjust_saturation(),
                lightness: app.get_adjust_lightness(),
                brightness: app.get_adjust_brightness(),
                contrast: app.get_adjust_contrast(),
            };
            if s.adjust_live(adjust) {
                redraw(&app, &mut s.canvas);
            } else if s.adjusting.is_none() {
                // Backed out of, or baked early: the strips at rest.
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_adjust_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.adjust_let_go() {
                redraw(&app, &mut s.canvas);
            }
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_effect_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.effect_values([app.get_effect_a(), app.get_effect_b(), app.get_effect_c()]) {
                redraw(&app, &mut s.canvas);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_effect_applied(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.apply_effect();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_effect_cancelled(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.cancel_effect();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
        });
    }
}

/// The Brushes menu ([205]): shown for the tools that take a tip, Round
/// and the installed brushes, which one the tool in hand has (Softness
/// greyed with a mask tip: the mask has its own falloff), and its spacing,
/// flow and dynamics ([286]).
fn show_tips(app: &App, studio: &Studio) {
    let tool = studio.canvas.tool().kind();
    let brushes = &studio.brushes;
    let chosen = brushes.chosen(tool);
    let round = ShapeTile { thumb: brushes.round_thumb().clone(), name: brushes::ROUND.into(), active: chosen == 0 };
    let tiles: Vec<ShapeTile> = std::iter::once(round)
        .chain(brushes.entries().iter().enumerate().map(|(i, entry)| ShapeTile {
            thumb: entry.thumb.clone(),
            name: entry.stencil.name.as_str().into(),
            active: chosen == i + 1,
        }))
        .collect();
    app.set_tips(ModelRc::new(VecModel::from(tiles)));
    app.set_takes_tip(tool.takes_tip());
    app.set_tip_name(brushes.name(tool).into());
    app.set_mask_tip(studio.canvas.tip().is_some());
    show_brush(app, &studio.canvas.settings());
    app.global::<ZBrush>().set_tweaked(brushes.tweaked(tool));
}

/// The Brushes menu's callbacks ([205]).
fn wire_brushes(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        // Read again each time it opens.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_tips_opened(move || {
            let Some(app) = weak.upgrade() else { return };
            read_brushes(&app, &studio);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_tip_chosen(move |index| {
            let (Some(app), Ok(index)) = (weak.upgrade(), usize::try_from(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_tip(index) {
                show(&app, &s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_designer_opened(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.status = match brushes::open_designer() {
                Ok(()) => "Opening Brushes: what it saves is in this menu the next time it opens.".to_owned(),
                Err(e) => format!("Couldn't open Brushes: {e}"),
            };
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_brush_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let tweaked = studio.borrow_mut().keep_brush();
            app.global::<ZBrush>().set_tweaked(tweaked);
        });
    }
    {
        // Back to preset ([398]).
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.global::<ZBrush>().on_to_preset(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.brush_to_preset() {
                show(&app, &s);
            }
        });
    }
}

/// Reads the installed brushes on a thread of its own (`brushes::read`),
/// at launch and each time the Brushes menu opens, and shows them.
fn read_brushes(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let mut s = studio.borrow_mut();
        if s.brushes.reading {
            return;
        }
        s.brushes.reading = true;
    }
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(brushes::read(&zyme_brush::list()));
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let found = receive.await.unwrap_or_default();
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.land_brushes(found);
        show(&app, &s);
    });
}

/// Draws a picture from the input folder blind, reads and scales it on a
/// thread of its own (a `.zyme` piece flattened), and lands it in hand, the
/// picture there committed to the ground first.
fn import(app: &App, studio: &Rc<RefCell<Studio>>) {
    let drawn = {
        let mut s = studio.borrow_mut();
        if s.importing {
            return;
        }
        match s.draw() {
            Ok(Some(drawn)) => {
                s.importing = true;
                drawn
            }
            Ok(None) => {
                show(app, &s);
                return;
            }
            Err(e) => {
                s.status = e;
                show(app, &s);
                return;
            }
        }
    };
    show(app, &studio.borrow());

    let (send, receive) = oneshot::channel();
    let path = drawn.path.clone();
    // Fitted to the piece's size as it is now: New can't change it while
    // a picture is being read, as nothing else can.
    let size = studio.borrow().canvas.piece.size();
    std::thread::spawn(move || {
        let read = piece::read(&path).map(|pixels| piece::fit(pixels, size));
        let _ = send.send(read);
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let read = receive.await.unwrap_or_else(|_| Err("the reader stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.importing = false;
        let name = drawn.path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        match read {
            Ok(pixels) => {
                // A fallback note from the draw stays; anything else clears.
                s.land(name, pixels, drawn.derived_from);
                // The first picture of a piece starts it from a fit.
                if std::mem::take(&mut s.blank) {
                    s.canvas.camera.fit();
                    show_camera(&app, &mut s.canvas);
                }
            }
            Err(e) => s.status = format!("Couldn't read {name}: {e}"),
        }
        redraw(&app, &mut s.canvas);
        show(&app, &s);
    });
}

/// Files dropped on the canvas at the view's point (`x`, `y`) ([203]), as
/// Z's ([116]): read and fitted on a thread of their own, as Import reads a
/// picture, then landed in hand where they were let go (the point is turned
/// into canvas pixels now, through the camera as it is at the drop).
fn drop_files(app: &App, studio: &Rc<RefCell<Studio>>, x: f32, y: f32, paths: Vec<PathBuf>) {
    let at = studio.borrow().canvas.drop_point(x, y);
    land_files(app, studio, paths, at, "dropped");
}

/// Files dropped or pasted (`what`, [250]) read and fitted on a thread of
/// their own, then landed in hand at canvas point `at`.
fn land_files(app: &App, studio: &Rc<RefCell<Studio>>, paths: Vec<PathBuf>, at: (i32, i32), what: &'static str) {
    let size = studio.borrow().canvas.piece.size();
    let count = paths.len();
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(piece::read_dropped(&paths, size));
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let (pictures, skipped) = receive.await.unwrap_or_else(|_| (Vec::new(), count));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.landed(pictures, skipped, at, what);
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &mut s.canvas);
    });
}

/// Dragging the picture in hand out of Promise ([224], Z's [117]): a lift
/// from the view (its press is `pointer_down`'s), offered as a file while
/// pressed and written by the time the drag starts. While one is out the
/// view takes no drops, so Promise's own PNG let go on its canvas lands as
/// nothing.
fn wire_drags(app: &App, studio: &Rc<RefCell<Studio>>) {
    let state = app.global::<CanvasState>();
    state.set_drag_data(drag::mark());
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_drag_began(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            app.global::<CanvasState>().set_takes_drops(false);
            s.drag_began();
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        state.on_drag_ended(move |left| {
            let Some(app) = weak.upgrade() else { return };
            let state = app.global::<CanvasState>();
            studio.borrow_mut().outbox.ended(left);
            state.set_takes_drops(true);
            state.set_drag_data(drag::mark());
        });
    }
}

/// The picture a drag out carries shows as itself under the pointer, at
/// most `DRAG_SIDE` pixels a side.
fn drag_image(pixels: &RgbaImage) -> slint::Image {
    let (width, height) = pixels.dimensions();
    let scale = (DRAG_SIDE as f32 / width.max(height).max(1) as f32).min(1.0);
    let side = |v: u32| ((v as f32 * scale).round() as u32).max(1);
    let small = image::imageops::thumbnail(pixels, side(width), side(height));
    let buffer =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(small.as_raw(), small.width(), small.height());
    slint::Image::from_rgba8(buffer)
}

/// The picture named on the command line: the first argument that isn't a
/// flag, as Z's.
fn named_picture(args: impl Iterator<Item = std::ffi::OsString>) -> Option<PathBuf> {
    args.map(PathBuf::from).find(|arg| !arg.to_str().is_some_and(|arg| arg.starts_with('-')))
}

/// The picture Promise was opened on ([224]): read and fitted on a thread
/// as a dropped file is (`piece::read_dropped`, a `.zyme` flattened), then
/// landed in hand at the canvas's centre (`Studio::opened`). Import waits
/// for it, as for any picture being read.
fn open_picture(app: &App, studio: &Rc<RefCell<Studio>>, path: PathBuf) {
    let size = {
        let mut s = studio.borrow_mut();
        s.importing = true;
        // A `.zyme` goes to the top of Open recent ([484]).
        remember_opened(app, &mut s, &path);
        show(app, &s);
        s.canvas.piece.size()
    };
    let (send, receive) = oneshot::channel();
    let paths = vec![path.clone()];
    std::thread::spawn(move || {
        let _ = send.send(piece::read_dropped(&paths, size));
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let (pictures, _) = receive.await.unwrap_or_default();
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.importing = false;
        s.opened(pictures, &path);
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &mut s.canvas);
    });
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    app.set_mod_name(zyme_canvas::keys::MOD.into());
    let rows: Vec<KeyRow> =
        keys::sheet().into_iter().map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() }).collect();
    app.set_key_rows(ModelRc::new(VecModel::from(rows)));
    // New's presets ([223]), Z's.
    let presets: Vec<SizePreset> = size::PRESETS.iter().map(|&(name, size)| size_row(name, size)).collect();
    app.set_presets(ModelRc::new(VecModel::from(presets)));
    // Joining adds Promise's entry at the defaults the first time, and makes
    // its folders.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, Some("No home folder: nothing to import.".to_owned())),
    };
    // The tool bar as the settings left it, in promise.json beside io.json.
    let file = io.as_ref().and_then(|io| settings::beside(io.config().file(), SLUG));
    let toolbar = Toolbar::open(file.clone());
    // And each brush's tip and spacing ([205]).
    let brushes = brushes::Brushes::open(file, &KINDS);
    // And the sizes New made lately, shared with Z in canvas.json beside
    // io.json ([248]): the first piece opens at the newest.
    let sizes = Remembered::open(io.as_ref().and_then(|io| Remembered::shared(io.config().file())));
    let studio = Rc::new(RefCell::new(Studio { toolbar, brushes, ..Studio::new(io, sizes) }));
    if let Some(e) = error {
        eprintln!("zyme-promise: {e}");
        studio.borrow_mut().status = e;
    }
    {
        let mut s = studio.borrow_mut();
        redraw(&app, &mut s.canvas);
        show(&app, &s);
        show_camera(&app, &mut s.canvas);
        show_toolbar(&app, &s.toolbar);
        show_recent(&app, &mut s);
    }

    {
        // A tile's right-click ▸ Show documentation ([265]): Docs at its
        // entry.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_show_docs(move |entry| {
            let Err(e) = zyme_app::docs::show(&entry) else { return };
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.status = format!("Couldn't open Docs: {e}");
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_tool_chosen(move |index| {
            let (Some(app), Some(tool)) = (weak.upgrade(), Tool::from_index(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_tool(tool) {
                show(&app, &s);
            }
        });
    }
    {
        // Every key-down in the window, through the one dispatcher.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_dispatch(move |mut press| {
            let Some(app) = weak.upgrade() else { return false };
            let then = {
                let mut s = studio.borrow_mut();
                // Shift is the canvas's own, never Slint's (`zyme_canvas::keys::HeldKey`).
                press.shift = s.canvas.shift.held();
                let press = key_press(press);
                let context = Context {
                    feather_sheet: app.get_feather_open(),
                    size_sheet: app.get_size_open(),
                    ..s.context(app.get_keys_open(), app.get_settings_open(), app.get_tool_drag_row() >= 0)
                };
                let Some(action) = keys::dispatch(&press, context) else {
                    return false;
                };
                let then = s.key(action);
                if then == Then::Show {
                    // `0` may have moved the view under a warp being dragged.
                    if s.canvas.view_moved() {
                        ask_frame(weak.clone(), Rc::clone(&studio));
                    }
                    redraw(&app, &mut s.canvas);
                    show(&app, &s);
                    show_camera(&app, &mut s.canvas);
                    show_size(&app, &s.canvas);
                }
                then
            };
            follow(&app, &studio, then);
            true
        });
    }
    {
        // A menu opening reads the file clipboard again ([250]), and the
        // canvas's right-click keeps its point for its Paste.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_paste_check(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.paste_check();
            app.set_can_paste(s.files_pastable);
        });
    }
    {
        // And drops the gone pieces from Open recent ([484]).
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_recent_check(move || {
            let Some(app) = weak.upgrade() else { return };
            show_recent(&app, &mut studio.borrow_mut());
        });
    }
    {
        let studio = Rc::clone(&studio);
        app.on_canvas_pointed(move |x, y| studio.borrow_mut().menu_point = (x, y));
    }
    {
        // Every menu item (and the top bar's Save), by its id: a key's
        // action as the key does it.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_menu_chosen(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let then = {
                let mut s = studio.borrow_mut();
                let then = s.menu(&id);
                // Whatever it did, or why it couldn't, shows.
                redraw(&app, &mut s.canvas);
                show(&app, &s);
                show_camera(&app, &mut s.canvas);
                show_size(&app, &s.canvas);
                then
            };
            follow(&app, &studio, then);
        });
    }
    {
        // New's size sheet made a piece ([223]): a typed size outside the
        // limits says why, and the sheet stays.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_size_accepted(move |width, height| {
            let Some(app) = weak.upgrade() else { return false };
            let size = match size::parse(&width, &height) {
                Ok(size) => size,
                Err(e) => {
                    app.set_size_note(e.into());
                    return false;
                }
            };
            let mut s = studio.borrow_mut();
            s.make_new(size);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
            true
        });
    }
    wire_closing(&app, &studio);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_toolbar_toggled(move |row| {
            let (Some(app), Ok(row)) = (weak.upgrade(), usize::try_from(row)) else { return };
            let mut s = studio.borrow_mut();
            if s.toggle_tool_row(row) {
                show(&app, &s);
                show_toolbar(&app, &s.toolbar);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_toolbar_moved(move |from, to| {
            let (Some(app), Ok(from), Ok(to)) = (weak.upgrade(), usize::try_from(from), usize::try_from(to)) else {
                return;
            };
            let mut s = studio.borrow_mut();
            if s.move_tool_row(from, to) {
                show(&app, &s);
                show_toolbar(&app, &s.toolbar);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_toolbar_reset(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.reset_toolbar();
            show(&app, &s);
            show_toolbar(&app, &s.toolbar);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_settings_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let settings = s.canvas.settings_mut();
            settings.size = app.global::<CanvasState>().get_size();
            settings.softness = app.get_softness();
            settings.strength = app.get_strength();
            settings.radius = app.get_radius();
            read_brush(&app, settings);
            // Select's options ([208]), as Z's.
            s.canvas.feather = app.get_feather();
            if let Some(finish) = s.finish() {
                *finish = Finish { feather: app.get_edge_feather(), anti_alias: app.get_anti_alias() };
            }
            if let Some(tolerance) = s.tolerance() {
                *tolerance = app.get_tolerance().round().clamp(0.0, 255.0) as u8;
            }
            let kind = s.canvas.tool().kind();
            if kind == Kind::Wand {
                s.canvas.wand.contiguous = app.get_contiguous();
            }
            if kind == Kind::Lasso {
                let magnet = &mut s.canvas.lasso.magnet;
                magnet.width = app.get_magnet_width().round().clamp(1.0, 40.0);
                magnet.contrast = app.get_contrast().round().clamp(1.0, 100.0) as u8;
            }
            // Shape from layer brightness's ([225]), as Z's.
            s.threshold = app.get_threshold().round().clamp(0.0, 255.0);
            s.shape_softness = app.get_shape_softness().round().clamp(0.0, 255.0);
        });
    }
    wire_brushes(&app, &studio);
    wire_adjust(&app, &studio);
    wire_select(&app, &studio);
    wire_shapes(&app, &studio);
    // The brushes the tools' tips are kept by ([205]).
    read_brushes(&app, &studio);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            // What the view's drag carries out, if the press goes past 8px:
            // a lift's file, else nothing, so the drag lets go of the
            // canvas's own press ([224], as Z's).
            let state = app.global::<CanvasState>();
            match s.pointer_down(x, y, control) {
                Down::Lifted(paths, image) => {
                    state.set_drag_image(image);
                    state.set_drag_data(drag::carrying(paths));
                }
                Down::Canvas | Down::Nothing => state.set_drag_data(DataTransfer::default()),
            }
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            // A lift let go before it was dragged: its file goes.
            s.outbox.withdraw();
            app.global::<CanvasState>().set_drag_data(drag::mark());
            s.pointer_up();
            redraw(&app, &mut s.canvas);
            show(&app, &s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
        });
    }
    {
        // Move's double-click on the picture in hand shows its handles
        // again ([129], [385]).
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_double_clicked(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.double_click(x, y) {
                redraw(&app, &mut s.canvas);
                show(&app, &s);
            }
        });
    }
    // The view's own callbacks (a drag's move, zoom, its size, the
    // navigation keys going up, focus loss) and Shift and Alt held.
    wire_canvas(&app, &studio);
    // Pictures dragged in from Files, the desktop or another program land in
    // hand where they're let go ([203]); `wire_canvas` says whether a drag
    // carries files. Always a copy.
    app.global::<CanvasState>().set_takes_drops(true);
    // Dragging the picture in hand out of Promise ([224]).
    wire_drags(&app, &studio);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_files_dropped(move |x, y, data| {
            let Some(app) = weak.upgrade() else { return };
            let paths: Vec<PathBuf> =
                data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
            if !paths.is_empty() {
                drop_files(&app, &studio, x, y, paths);
            }
        });
    }
    {
        // The blend of the picture in hand; the ground's is always Normal.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_blend_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&blend) = usize::try_from(index).ok().and_then(|i| BLENDS.get(i)) else { return };
            let mut s = studio.borrow_mut();
            if !s.in_hand() || s.canvas.pressing() {
                return;
            }
            s.canvas.piece.set_blend(blend);
            redraw(&app, &mut s.canvas);
            show(&app, &s);
        });
    }
    {
        // The opacity of the picture in hand, live while it's dragged, as
        // Z's slider.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_opacity_changed(move |value| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.in_hand() && !s.canvas.pressing() && s.canvas.piece.adjust_opacity(value / 100.0) {
                redraw(&app, &mut s.canvas);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_opacity_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.piece.settle_props();
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_choose_input(move || {
            if let Some(app) = weak.upgrade() {
                choose_folder(&app, &studio, true);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_choose_output(move || {
            if let Some(app) = weak.upgrade() {
                choose_folder(&app, &studio, false);
            }
        });
    }

    // A change made elsewhere (Files' menus or following a rename, another
    // Promise) shows within a second. One stat a second when nothing changed.
    let tick = slint::Timer::default();
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut s) = studio.try_borrow_mut() else { return };
            if s.io.as_mut().is_some_and(AppIo::refresh) || app.get_settings_open() {
                // Open, the panel also shows a folder that went missing or came back.
                show_folders(&app, &s);
            }
            // A picture copied in Files ([250]) turns Paste on.
            if s.paste_check() {
                app.set_can_paste(s.files_pastable);
            }
        });
    }

    // `zyme-promise PICTURE` ([224], the `.desktop`'s `%f`): the picture
    // lands in hand on the empty canvas as a drop would, a `.zyme`
    // flattened. Promise is the default for no type: a `.zyme` opens in Z.
    if let Some(path) = named_picture(std::env::args_os().skip(1)) {
        open_picture(&app, &studio, std::path::absolute(&path).unwrap_or(path));
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;
    use slint::Model as _;
    use zyme_canvas::piece::Piece;
    // A first run's size, 4:5, what these tests' pieces are.
    use zyme_canvas::size::DEFAULT as SIZE;

    /// Renders the window on Qt in each look ([354]), to compare Original with
    /// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
    /// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-promise -- --ignored the_window_rendered_in_each_look`.
    #[test]
    #[ignore = "renders on Qt, by hand"]
    fn the_window_rendered_in_each_look() {
        if std::env::var("ZYME_LOOK_SHOT").is_err() {
            return;
        }
        zyme_app::init("zyme-promise").expect("Qt");
        let app = App::new().expect("window");
        app.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
        let studio = studio_with_a_layer();
        show(&app, &studio);
        zyme_app::testing::render_each_look(&app, "promise");
    }

    fn studio_with_a_layer() -> Studio {
        let mut studio = Studio::new(None, Remembered::open(None));
        land(&mut studio, [90, 90, 90, 255], 200);
        studio
    }

    /// A `size`-pixel square of `colour` lands in hand, as an import does.
    fn land(studio: &mut Studio, colour: [u8; 4], size: u32) {
        studio.land("test".to_owned(), RgbaImage::from_pixel(size, size, image::Rgba(colour)), "test.png".to_owned());
    }

    /// The picture in hand put at `x` across the canvas, as Move would.
    fn hand_at(studio: &mut Studio, x: i32) {
        if let Some(layer) = studio.canvas.piece.layer_mut() {
            layer.props.x = x;
        }
        studio.canvas.piece.touch(studio.canvas.piece.bounds());
    }

    fn ground(studio: &Studio) -> &Layer {
        &studio.canvas.piece.doc.layers[0]
    }

    fn stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
        studio.press(from.0, from.1);
        studio.canvas.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        studio.canvas.drag(to.0, to.1);
        studio.release();
    }

    fn scratch(name: &str) -> (Config, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-promise-io-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        (Config::at(dir.join("config/io.json"), dir.join("Zyme")), dir)
    }

    #[test]
    fn draws_from_the_input_folder_as_set_and_falls_back_when_it_is_gone() {
        let (config, dir) = scratch("draw");
        let (io, error) = config.join(SLUG, true);
        assert!(error.is_none());
        let mut studio = Studio::new(Some(io), Remembered::open(None));
        assert_eq!(studio.draw(), Ok(None));
        assert!(studio.status.starts_with("Nothing to import"));

        let mine = dir.join("mine");
        std::fs::create_dir_all(&mine).expect("mine");
        RgbaImage::new(2, 2).save(mine.join("a.png")).expect("png");
        // Set elsewhere: seen on the next draw.
        config.join(SLUG, true).0.set_input(mine.clone()).expect("set");
        assert_eq!(studio.draw().expect("draw").map(|d| d.path), Some(mine.join("a.png")));
        assert_eq!(studio.status, "");

        // Gone: the fallback is drawn from, and said.
        std::fs::remove_dir_all(&mine).expect("remove");
        RgbaImage::new(2, 2).save(dir.join("Zyme/b.png")).expect("png");
        assert_eq!(studio.draw().expect("draw").map(|d| d.path), Some(dir.join("Zyme/b.png")));
        assert!(studio.status.contains("is missing: drawing from"), "{}", studio.status);
        assert_eq!(config.read().expect("read")[SLUG].input, Some(mine), "the setting stays");
    }

    #[test]
    fn a_piece_in_the_input_folder_lands_as_one_flat_layer() {
        let (config, dir) = scratch("piece");
        let (io, _) = config.join(SLUG, true);
        let mut doc = zyme_format::Document::new(40, 50);
        doc.layers.push(zyme_format::Layer::new("red", RgbaImage::from_pixel(40, 50, image::Rgba([255, 0, 0, 255]))));
        doc.layers.push(zyme_format::Layer::new("blue", RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 255, 255]))));
        // Its hue turned in Z ([122]): it lands as Z shows it.
        doc.layers[1].props.adjust.hue = 180.0;
        let path = dir.join("Zyme/old.zyme");
        zyme_format::save_as(&path, &mut doc).expect("save");

        let mut studio = Studio::new(Some(io), Remembered::open(None));
        let drawn = studio.draw().expect("draw").expect("the piece");
        assert_eq!(drawn.path, path);
        let pixels = piece::read(&drawn.path).expect("flattened");
        assert_eq!(pixels.dimensions(), (40, 50));
        assert_eq!(pixels.get_pixel(0, 0), &image::Rgba([255, 255, 0, 255]), "blue turned to yellow");
        assert_eq!(pixels.get_pixel(20, 20), &image::Rgba([255, 0, 0, 255]));
        studio.land("old".to_owned(), piece::fit(pixels, SIZE), drawn.derived_from);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "the ground and the picture in hand");
        assert_eq!(
            studio.canvas.piece.doc.layers[1].props.derived_from.as_deref(),
            Some(path.to_str().expect("utf-8"))
        );
    }

    #[test]
    fn save_opens_in_the_output_folder() {
        let (config, dir) = scratch("save");
        let (mut io, _) = config.join(SLUG, true);
        assert_eq!(Piece::new(SIZE.0, SIZE.1).suggested(Some(&io.output())), dir.join("Promise/untitled.zyme"));
        io.set_output(dir.join("gone")).expect("set");
        assert_eq!(Some(io.output()), std::env::home_dir());
    }

    /// A first run's piece is 1600 × 2000, and a picture is fitted to it.
    /// New asks for the size ([223]): the sheet makes a piece at it, a
    /// clear ground that size, the camera on it.
    #[test]
    fn a_first_run_is_1600_by_2000_and_new_makes_the_size_asked_for() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.canvas.piece.size(), (1600, 2000));
        let fitted = piece::fit(RgbaImage::new(4000, 4000), SIZE);
        assert_eq!(fitted.dimensions(), (1040, 1040), "65% of the narrower side");
        studio.canvas.piece.unsaved = false;
        assert_eq!(studio.menu("file.new"), Then::SizeSheet(true), "a saved piece: the sheet at once");
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "nothing cleared until Make");
        studio.make_new((2560, 1440));
        assert_eq!(studio.canvas.piece.size(), (2560, 1440));
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1, "a clear ground, nothing in hand");
        assert_eq!(ground(&studio).pixels().dimensions(), (2560, 1440));
        assert_eq!(studio.canvas.camera.canvas(), (2560.0, 1440.0));
        assert_eq!(studio.sizes.size(), (2560, 1440), "offered next time");
    }

    /// A piece can be started at each of Z's presets and at a typed size
    /// ([223]), and it works there: a picture lands, commits into a ground
    /// that size, and saves at it.
    #[test]
    fn every_preset_and_a_typed_size_make_commit_and_save() {
        let (_, dir) = scratch("presets");
        let typed = size::parse("1234", " 777").expect("typed");
        assert!(size::parse("63", "100").is_err(), "64–8192 a side");
        for (i, made) in size::PRESETS.iter().map(|&(_, size)| size).chain([typed]).enumerate() {
            let mut studio = Studio::new(None, Remembered::open(None));
            assert!(studio.new_piece(), "a clear piece: the sheet opens");
            studio.make_new(made);
            land(&mut studio, [200, 40, 40, 255], 50);
            studio.commit();
            assert_eq!(ground(&studio).pixels().dimensions(), made);
            let path = dir.join(format!("piece-{i}.zyme"));
            let saved = studio.canvas.piece.save(Some(&path)).expect("saved");
            let doc = zyme_format::load(&saved).expect("loaded");
            assert_eq!((doc.width, doc.height), made, "saved at its size");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The sizes New made are kept in `canvas.json`, shared with Z ([223],
    /// [248]): after a restart the first piece opens at the newest, and New
    /// offers it. Nothing in Promise changes a piece's size afterwards:
    /// there's no Canvas size.
    #[test]
    fn the_size_survives_a_restart_and_nothing_resizes_the_piece() {
        let (config, dir) = scratch("sizes");
        let file = Remembered::shared(config.file()).expect("beside");
        let studio = Studio::new(None, Remembered::open(Some(file.clone())));
        assert_eq!(studio.canvas.piece.size(), SIZE, "nothing remembered yet");
        assert!(studio.sizes.recent().is_empty(), "and no recent list");
        let mut studio = studio;
        assert!(studio.new_piece());
        studio.make_new((777, 333));
        let stored = settings::read(&file).expect("canvas.json");
        assert_eq!(stored["recent"][0][0], 777);
        assert_eq!(file.file_name().and_then(|name| name.to_str()), Some("canvas.json"));

        // A restart.
        let mut again = Studio::new(None, Remembered::open(Some(file)));
        assert_eq!(again.canvas.piece.size(), (777, 333), "the first piece at the size remembered");
        assert_eq!(ground(&again).pixels().dimensions(), (777, 333));
        assert_eq!(again.sizes.size(), (777, 333), "and New offers it");

        // No Canvas size, by menu or by Z's key; and the commands that
        // change pixels leave the size as it is.
        assert!(menus::item("image.canvas-size").is_none());
        let canvas_size =
            zyme_canvas::keys::KeyPress { text: "c".into(), command: true, shift: true, ..Default::default() };
        assert_eq!(keys::dispatch(&canvas_size, again.context(false, false, false)), None);
        land(&mut again, [10, 200, 10, 255], 2000);
        again.commit();
        assert_eq!(again.menu("select.all"), Then::Show);
        assert_eq!(again.menu("edit.clear"), Then::Show);
        assert_eq!(again.canvas.piece.size(), (777, 333));
        assert_eq!(ground(&again).pixels().dimensions(), (777, 333), "what hung off cropped at the commit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A size made from New in Z is the one Promise's New opens on, at the
    /// top of its recent list, while Promise runs ([248]).
    #[test]
    fn a_size_made_in_z_is_offered_in_promise() {
        let (config, dir) = scratch("shared-sizes");
        let file = Remembered::shared(config.file()).expect("beside");
        let mut studio = Studio::new(None, Remembered::open(Some(file.clone())));
        assert!(studio.new_piece());
        studio.make_new((2560, 1440));
        // Z, with the same file, makes a 2256 × 1504 piece.
        Remembered::open(Some(file)).remember((2256, 1504)).expect("written");
        assert_eq!(studio.sizes.size(), (2256, 1504), "New opens on it");
        assert_eq!(studio.sizes.recent(), [(2256, 1504), (2560, 1440)], "at the top of the list");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No tool runs out (`apps/promise.md` §2): every brush strokes again
    /// and again, each stroke marking and the next press starting.
    #[test]
    fn every_tool_works_without_limit() {
        for tool in Tool::ALL.into_iter().filter(|tool| tool.kind().is_brush()) {
            let mut studio = studio_with_a_layer();
            assert!(studio.choose_tool(tool));
            for _ in 0..40 {
                stroke(&mut studio, (800.0, 1000.0), (820.0, 1000.0));
            }
            assert!(studio.choose_tool(tool), "{} is still to hand", tool.name());
            studio.press(800.0, 1000.0);
            assert!(studio.canvas.stroking(), "{} starts a 41st stroke", tool.name());
            studio.release();
            assert_eq!(studio.status, "");
        }
    }

    /// No key marks by itself: every key the dispatcher takes, with every
    /// tool in hand, mid-press or not, leaves the pixels as they were.
    #[test]
    fn no_key_marks() {
        let texts = ["v", "b", "d", "e", "s", "g", "i", "0", "?", "[", "]", "{", "}", " ", "\u{1b}", "\u{11}"];
        for tool in Tool::ALL {
            for pressing in [false, true] {
                let mut studio = studio_with_a_layer();
                studio.canvas.camera.set_view(900.0, 800.0);
                studio.choose_tool(tool);
                if pressing {
                    let (x, y) = studio
                        .canvas
                        .piece
                        .layer()
                        .map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
                    studio.press(x, y);
                }
                studio.canvas.piece.redraw();
                let before = studio.canvas.piece.flat().clone();
                for text in texts {
                    for (shift, command) in [(false, false), (true, false), (false, true), (true, true)] {
                        let press =
                            zyme_canvas::keys::KeyPress { text: text.into(), shift, command, ..Default::default() };
                        let context = studio.context(false, false, false);
                        if let Some(action) = keys::dispatch(&press, context) {
                            studio.key(action);
                        }
                    }
                }
                studio.canvas.hand.drop_keys();
                studio.canvas.piece.redraw();
                assert!(*studio.canvas.piece.flat() == before, "{}: nothing marked", tool.name());
            }
        }
    }

    /// A studio with Warp in hand and the camera at `zoom`, on the canvas's
    /// middle, where the layers land.
    fn studio_at_zoom(zoom: f32) -> Studio {
        let mut studio = studio_with_a_layer();
        studio.canvas.camera.set_view(900.0, 800.0);
        studio.canvas.camera.zoom_at((450.0, 400.0), zoom);
        assert_eq!(studio.canvas.camera.zoom(), zoom);
        studio.choose_tool(Tool::Warp);
        studio
    }

    /// Save commits first, and a commit waits for a press to be let go
    /// (while a node is dragged its preview stands in the layer, too): Save
    /// waits for the release.
    #[test]
    fn save_waits_for_a_warp_to_land() {
        let mut studio = studio_at_zoom(0.4);
        let (x, y) = studio.canvas.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        studio.press(x, y);
        assert_eq!(studio.key(Action::Save), Then::Nothing, "a node taken but not dragged");
        studio.canvas.moved(x - 30.0, y - 30.0);
        studio.canvas.frame();
        assert_eq!(studio.key(Action::Save), Then::Nothing);
        assert_eq!(studio.key(Action::Export), Then::Nothing);
        studio.release();
        assert_eq!(studio.key(Action::Save), Then::Save);
        assert_eq!(studio.key(Action::Export), Then::Export);
    }

    /// Every menu item that has a key goes as its key's action ([204]):
    /// Edit ▸ Commit to the ground commits as Enter does, Throw away throws
    /// as Delete does, and File's Save, Export and Import leave the window
    /// what the keys do. New is click only, and asks twice.
    #[test]
    fn the_menus_go_by_their_keys() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.menu("edit.commit"), Then::Show);
        assert_eq!(studio.status, "Committed to the ground.");
        assert!(!studio.in_hand());
        land(&mut studio, [255, 0, 0, 255], 100);
        assert_eq!(studio.menu("edit.throw-away"), Then::Show);
        assert_eq!(studio.status, "Thrown away.");
        assert_eq!(studio.menu("file.save"), Then::Save);
        assert_eq!(studio.menu("file.export"), Then::Export);
        assert_eq!(studio.menu("file.import"), Then::Import);
        assert_eq!(studio.menu("edit.keys"), Then::Sheet(true));
        assert_eq!(studio.menu("file.settings"), Then::Settings);
        assert_eq!(studio.menu("file.save-as"), Then::Nothing, "no Save As");
        // New on an unsaved piece asks first, then asks for the size, and
        // the size sheet's Make clears it.
        assert_eq!(studio.menu("file.new"), Then::Show);
        assert_eq!(studio.canvas.piece.doc.layers[0].pixels().get_pixel(800, 1000).0, [90, 90, 90, 255]);
        assert_eq!(studio.menu("file.new"), Then::SizeSheet(true));
        assert_eq!(studio.canvas.piece.doc.layers[0].pixels().get_pixel(800, 1000).0, [90, 90, 90, 255]);
        studio.make_new(SIZE);
        assert_eq!(studio.canvas.piece.doc.layers[0].pixels().get_pixel(800, 1000).0[3], 0, "cleared");
    }

    /// Export as PNG commits the picture in hand, as Save does, then
    /// writes the canvas flattened into the output folder, untrimmed, named
    /// `untitled-<stamp>.png` until the piece is saved.
    #[test]
    fn export_commits_and_writes_the_canvas_into_the_output_folder() {
        let (config, dir) = scratch("export");
        let (io, _) = config.join(SLUG, true);
        let mut studio = Studio::new(Some(io), Remembered::open(None));
        land(&mut studio, [0, 0, 255, 255], 200);
        let job = studio.export("20261110-120000".to_owned()).expect("a job");
        assert!(!studio.in_hand(), "committed first");
        assert!(studio.export("20261110-120001".to_owned()).is_none(), "one at a time");
        let written = job.run();
        studio.exported(written.clone());
        let path = written.expect("written");
        assert_eq!(path, dir.join("Promise/untitled-20261110-120000.png"));
        assert_eq!(studio.status, "Exported untitled-20261110-120000.png");
        let png = image::open(&path).expect("a PNG").to_rgba8();
        assert_eq!(png.dimensions(), SIZE, "the whole canvas, untrimmed");
        assert_eq!(png.get_pixel(800, 1000).0, [0, 0, 255, 255]);
        assert_eq!(png.get_pixel(0, 0).0[3], 0, "its alpha kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The tool bar follows the settings' TOOLBAR list: a tool taken off
    /// it is still picked up by its key, and the status line says so.
    #[test]
    fn a_tool_off_the_bar_keeps_its_key() {
        let mut studio = Studio::new(None, Remembered::open(None));
        assert!(studio.toggle_tool_row(1));
        assert_eq!(studio.status, "Took Blur off the tool bar: B still picks it up.");
        assert!(!studio.toolbar.shown().any(|tool| tool == Tool::Blur));
        let press = zyme_canvas::keys::KeyPress { text: "b".into(), ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("B");
        studio.key(action);
        assert_eq!(studio.canvas.tool(), Tool::Blur);
        assert!(studio.move_tool_row(0, 5));
        assert_eq!(studio.status, "Moved Move to 6 of 8 on the tool bar.");
        studio.reset_toolbar();
        assert!(studio.toolbar.shown().eq(Tool::ALL));
    }

    /// Closing the window on an unsaved piece keeps it and opens the close
    /// sheet, which Cancel closes again; a saved piece closes at once.
    #[test]
    fn closing_an_unsaved_piece_asks_first() {
        use slint::platform::WindowEvent;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let studio = Rc::new(RefCell::new(studio_with_a_layer()));
        wire_closing(&app, &studio);
        app.show().expect("shown");

        studio.borrow_mut().canvas.piece.unsaved = true;
        app.window().dispatch_event(WindowEvent::CloseRequested);
        assert!(app.window().is_visible(), "an unsaved piece keeps the window");
        assert!(app.get_closing_open(), "and asks");
        app.invoke_close_closing_sheet();
        assert!(!app.get_closing_open(), "Cancel keeps Promise open");
        assert!(app.window().is_visible());

        studio.borrow_mut().canvas.piece.unsaved = false;
        app.window().dispatch_event(WindowEvent::CloseRequested);
        assert!(!app.get_closing_open(), "a saved piece doesn't ask");
        assert!(!app.window().is_visible(), "it just closes");
    }

    /// A session of imports never holds more than the ground and the
    /// picture in hand: each import commits the last, its blend and opacity
    /// baked. Save commits and writes one flat layer with no lineage.
    #[test]
    fn imports_keep_two_layers_and_a_save_writes_one() {
        let mut studio = Studio::new(None, Remembered::open(None));
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1, "the ground alone");
        assert!(!studio.in_hand());
        for colour in [[255, 255, 255, 255], [255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 0, 255]] {
            land(&mut studio, colour, 200);
            assert_eq!(studio.canvas.piece.doc.layers.len(), 2);
            assert!(studio.in_hand());
            assert_eq!(studio.canvas.piece.current(), Some(1), "the picture in hand is worked");
        }
        // Black at half opacity over the green committed under it.
        assert!(studio.canvas.piece.adjust_opacity(0.5));
        studio.canvas.piece.settle_props();
        let (dir, path) = {
            let dir = std::env::temp_dir().join(format!("zyme-promise-save-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            let path = dir.join("piece.zyme");
            (dir, path)
        };
        // What `save_piece` does before the save itself.
        assert!(studio.commit());
        studio.canvas.piece.save(Some(&path)).expect("saved");
        let doc = piece::open(&path).expect("opened");
        assert_eq!(doc.layers.len(), 1, "one flattened layer");
        let layer = &doc.layers[0];
        assert_eq!(layer.props.name, GROUND);
        assert_eq!(layer.props.derived_from, None);
        assert_eq!(layer.pixels().dimensions(), SIZE);
        let middle = layer.pixels().get_pixel(800, 1000).0;
        assert!((126..=129).contains(&middle[1]) && middle[0] == 0 && middle[3] == 255, "baked: {middle:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Enter commits the picture in hand; with nothing in hand it says so.
    #[test]
    fn enter_commits_the_picture_in_hand() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.key(Action::Commit), Then::Show);
        assert!(!studio.in_hand());
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255]);
        assert_eq!(studio.status, "Committed to the ground.");
        studio.key(Action::Commit);
        assert_eq!(studio.status, "Nothing in hand to commit.");
    }

    /// Delete throws the picture in hand away for good, the ground as it
    /// was; with nothing in hand it does nothing and says so.
    #[test]
    fn delete_throws_the_picture_in_hand_away() {
        let mut studio = studio_with_a_layer();
        assert_eq!(studio.key(Action::ThrowAway), Then::Show);
        assert!(!studio.in_hand());
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(ground(&studio).props.name, GROUND);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0[3], 0, "nothing committed");
        studio.canvas.piece.redraw();
        let before = studio.canvas.piece.flat().clone();
        studio.key(Action::ThrowAway);
        assert_eq!(studio.status, "Nothing in hand to throw away.");
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        studio.canvas.piece.redraw();
        assert!(*studio.canvas.piece.flat() == before);
    }

    /// With nothing in hand Move and Warp have nothing to act on: a press
    /// does nothing to the ground, and the status line says so.
    #[test]
    fn move_and_warp_need_a_picture_in_hand() {
        let mut studio = studio_with_a_layer();
        assert!(studio.commit());
        for (tool, said) in [(Tool::Move, "Nothing in hand to move."), (Tool::Warp, "Nothing in hand to gwarp.")] {
            assert!(studio.choose_tool(tool));
            studio.press(800.0, 1000.0);
            assert!(!studio.canvas.stroking(), "{}", tool.name());
            assert_eq!(studio.status, said);
            studio.canvas.drag(900.0, 1100.0);
            studio.release();
            assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255]);
            assert_eq!((ground(&studio).props.x, ground(&studio).props.y), (0, 0));
        }
    }

    /// With nothing in hand the brushes work the ground: Smudge carries one
    /// committed picture across the seam into the other.
    #[test]
    fn a_brush_with_nothing_in_hand_smudges_across_the_seam() {
        let mut studio = Studio::new(None, Remembered::open(None));
        land(&mut studio, [255, 0, 0, 255], 200);
        hand_at(&mut studio, 600);
        land(&mut studio, [0, 0, 255, 255], 200);
        hand_at(&mut studio, 800);
        assert!(studio.commit());
        let seam = |studio: &Studio| (805..860).map(|x| ground(studio).pixels().get_pixel(x, 1000).0[0]).max();
        assert_eq!(seam(&studio), Some(0), "pure blue past the seam");
        assert!(studio.choose_tool(Tool::Smudge));
        studio.press(760.0, 1000.0);
        assert!(studio.canvas.stroking());
        for step in 1..=20 {
            studio.canvas.drag(760.0 + step as f32 * 5.0, 1000.0);
        }
        studio.release();
        assert!(seam(&studio).is_some_and(|red| red > 0), "red carried into the blue");
        assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
        assert_eq!(ground(&studio).pixels().dimensions(), SIZE, "the ground stays the canvas's size");
    }

    /// [246]: Erase pressed off the picture in hand and dragged onto it
    /// erases from where it crosses in, as Z's does (`zyme_canvas`); one
    /// that never reaches it marks nothing.
    #[test]
    fn erase_pressed_off_the_picture_erases_where_it_crosses_in() {
        let mut studio = studio_with_a_layer();
        assert!(studio.choose_tool(Tool::Erase));
        let at = studio.canvas.piece.layer_rect();
        let y = (at.y0 + at.y1) as f32 / 2.0;
        let alpha = |studio: &Studio, x: i32| {
            let layer = studio.canvas.piece.layer().expect("in hand");
            layer.pixels().get_pixel((x - layer.props.x) as u32, (y as i32 - layer.props.y) as u32)[3]
        };
        let before = studio.canvas.piece.layer().map(|layer| layer.pixels().clone());
        studio.press(at.x0 as f32 - 300.0, y - 300.0);
        studio.canvas.drag(at.x0 as f32 - 200.0, y - 200.0);
        assert!(!studio.canvas.release(), "a stroke off the picture marks nothing");
        assert!(studio.canvas.piece.layer().map(|layer| layer.pixels().clone()) == before);
        studio.press(at.x0 as f32 - 80.0, y);
        for step in 1..=20 {
            studio.canvas.drag(at.x0 as f32 - 80.0 + step as f32 * 9.0, y);
        }
        assert!(studio.canvas.release(), "it marked");
        assert!(alpha(&studio, at.x0 + 5) < 16 && alpha(&studio, at.x0 + 80) < 16, "erased from the edge in");
        assert_eq!(alpha(&studio, at.x0 + 150), 255, "past where it stopped");
    }

    fn png(dir: &std::path::Path, name: &str, colour: [u8; 4]) -> PathBuf {
        let path = dir.join(name);
        RgbaImage::from_pixel(100, 100, image::Rgba(colour)).save(&path).expect("png");
        path
    }

    /// A PNG dragged from Files lands in hand at the drop point, its path its
    /// lineage, and the picture that was in hand is committed to the ground.
    #[test]
    fn a_dropped_png_lands_in_hand_and_commits_the_one_before() {
        let (_, dir) = scratch("drop");
        let path = png(&dir, "red.png", [255, 0, 0, 255]);
        let mut studio = studio_with_a_layer();
        let (pictures, skipped) = piece::read_dropped(std::slice::from_ref(&path), SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (300, 400)), 1);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255], "committed");
        let hand = &studio.canvas.piece.doc.layers[1];
        assert_eq!(hand.props.name, "red");
        assert_eq!(hand.props.derived_from.as_deref(), path.to_str());
        let (width, height) = hand.pixels().dimensions();
        assert_eq!((width, height), (1040, 1040), "fitted within 65% of the canvas");
        assert_eq!((hand.props.x + width as i32 / 2, hand.props.y + height as i32 / 2), (300, 400), "centred");
        assert_eq!(studio.canvas.piece.current(), Some(1));
        assert_eq!(studio.status, "");
        assert!(path.exists(), "always a copy");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A PNG copied (here cut) in Files on another workspace pastes into
    /// hand ([250]): Mod + V and Edit ▸ Paste at the view's centre, the
    /// canvas's right-click Paste where it was clicked, landing as a drop
    /// there does. A text file beside it is skipped; the source and the
    /// clipboard are untouched; with no picture on it Paste greys and says so.
    #[test]
    fn a_picture_copied_in_files_pastes_into_hand() {
        use zyme_filing::clipboard::Clip;
        use zyme_filing::ops::Paste;
        let (_, dir) = scratch("paste");
        let red = png(&dir, "red.png", [255, 0, 0, 255]);
        std::fs::write(dir.join("notes.txt"), "words").expect("text");
        let mut studio = studio_with_a_layer();
        studio.canvas.camera.set_view(900.0, 800.0);
        studio.files = Clipboard::at(&dir.join("run"));
        assert!(!studio.paste_check(), "nothing copied");
        assert_eq!(studio.key(Action::Paste), Then::Show);
        assert_eq!(studio.status, "Nothing to paste: copy a picture in Files first.");

        let cut = Clip { paths: vec![dir.join("notes.txt"), red.clone()], how: Paste::Move };
        studio.files.write(&cut).expect("cut in Files");
        assert!(studio.paste_check(), "Paste is on");
        let press = zyme_canvas::keys::KeyPress { text: "v".into(), command: true, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("Mod + V");
        let centre = studio.canvas.drop_point(450.0, 400.0);
        assert_eq!(studio.key(action), Then::Paste(vec![red.clone()], centre), "at the view's centre");
        assert_eq!(studio.menu("edit.paste"), Then::Paste(vec![red.clone()], centre), "Edit ▸ Paste");
        studio.menu_point = (120.0, 90.0);
        let here = studio.canvas.drop_point(120.0, 90.0);
        assert_ne!(here, centre);
        assert_eq!(studio.menu("edit.paste-here"), Then::Paste(vec![red.clone()], here), "where it was clicked");

        let (pictures, skipped) = piece::read_dropped(std::slice::from_ref(&red), SIZE);
        assert_eq!(studio.landed(pictures, skipped, here, "pasted"), 1);
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [90, 90, 90, 255], "the one before committed");
        let hand = &studio.canvas.piece.doc.layers[1];
        assert_eq!(hand.props.name, "red");
        assert_eq!(hand.props.derived_from.as_deref(), red.to_str());
        assert!(red.exists(), "a cut in Files is a copy here");
        assert_eq!(studio.files.read(), Some(cut), "and stays on the clipboard");

        let (pictures, skipped) = piece::read_dropped(&[dir.join("gone.png")], SIZE);
        assert_eq!(studio.landed(pictures, skipped, here, "pasted"), 0);
        assert_eq!(studio.status, "Nothing added: Promise can't open the 1 file pasted.");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Several files land in order, each committing the one before, so the
    /// last is in hand; what Promise can't open is skipped and counted.
    #[test]
    fn several_drops_land_in_order_and_the_unreadable_are_counted() {
        let (_, dir) = scratch("drops");
        let text = dir.join("notes.txt");
        std::fs::write(&text, "not a picture").expect("text");
        let paths = [
            png(&dir, "red.png", [255, 0, 0, 255]),
            text,
            png(&dir, "blue.png", [0, 0, 255, 255]),
            dir.join("gone.png"),
        ];
        let mut studio = Studio::new(None, Remembered::open(None));
        let (pictures, skipped) = piece::read_dropped(&paths, SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (800, 1000)), 2);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "the ground and the last in hand");
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, "blue");
        assert_eq!(ground(&studio).pixels().get_pixel(800, 1000).0, [255, 0, 0, 255], "red committed under it");
        assert_eq!(studio.status, "Skipped 2 files Promise can't open.");

        let (pictures, skipped) = piece::read_dropped(&paths[1..2], SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (800, 1000)), 0);
        assert_eq!(studio.status, "Nothing added: Promise can't open the 1 file dropped.");
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, "blue", "still in hand");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// None is taken mid-gesture: a drop during a press lands nothing.
    #[test]
    fn a_drop_mid_gesture_lands_nothing() {
        let (_, dir) = scratch("drop-press");
        let path = png(&dir, "red.png", [255, 0, 0, 255]);
        let mut studio = studio_with_a_layer();
        assert!(studio.choose_tool(Tool::Blur));
        studio.press(800.0, 1000.0);
        assert!(studio.canvas.pressing());
        let (pictures, skipped) = piece::read_dropped(&[path], SIZE);
        assert_eq!(studio.dropped(pictures, skipped, (300, 400)), 0);
        assert_eq!(studio.status, "Nothing added: let go of the canvas first.");
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, "test", "the one in hand stays");
        studio.release();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The edge crops: what hangs off the canvas is gone at the commit.
    #[test]
    fn the_commit_crops_what_hangs_off() {
        let mut studio = Studio::new(None, Remembered::open(None));
        land(&mut studio, [255, 0, 0, 255], 200);
        hand_at(&mut studio, -100);
        assert!(studio.commit());
        let ground = ground(&studio);
        assert_eq!((ground.props.x, ground.props.y), (0, 0));
        assert_eq!(ground.pixels().dimensions(), SIZE, "nothing past the edge");
        assert_eq!(ground.pixels().get_pixel(0, 1000).0, [255, 0, 0, 255]);
        assert_eq!(ground.pixels().get_pixel(100, 1000).0[3], 0);
        assert!(studio.canvas.clip, "no Clip to canvas to turn off");
    }

    /// The Brushes menu ([205], Z's [185]): beside Size for Blur, Noise and
    /// Erase and not for Smudge; it lists Round and the installed brushes;
    /// an entry picked is the tool's tip, Softness greys and Spacing shows;
    /// each of the three strokes with it; and the choice, kept in
    /// `promise.json`, survives a restart. A bundle gone is Round.
    #[test]
    fn the_brushes_menu_gives_blur_noise_and_erase_a_mask_tip() {
        use i_slint_backend_testing::ElementHandle;
        use slint::LogicalPosition;
        use slint::Model;
        use slint::platform::{PointerEventButton, WindowEvent};
        let (_, dir) = scratch("brushes");
        let mask = zyme_brush::Mask {
            width: 64,
            height: 64,
            data: (0..64 * 64).map(|i| if i % 64 < 32 { u16::MAX } else { 0 }).collect(),
        };
        let manifest = zyme_brush::Manifest {
            zyme_brush: zyme_brush::VERSION,
            name: "Half".to_owned(),
            width: 64,
            height: 64,
            derived_from: None,
        };
        zyme_brush::save(&dir.join("half.zb"), &zyme_brush::Brush { manifest, mask }).expect("bundle");
        // Its own preset ([398]): a quarter of the size apart, at 80% flow.
        let preset = zyme_brush::Preset { spacing: 0.25, flow: 0.8, ..Default::default() };
        zyme_brush::save_preset(&dir.join("half.zb"), &preset).expect("preset");
        let half = |file: &str| std::fs::read(dir.join("half.zb").join(file)).expect("bundle file");
        let untouched = (half("manifest.json"), half("mask.png"), half("dynamics.json"));
        let file = dir.join("promise.json");

        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.brushes = brushes::Brushes::open(Some(file.clone()), &KINDS);
        // A checker in hand, so Blur has something to soften.
        let checker = RgbaImage::from_fn(400, 400, |x, y| {
            image::Rgba(if (x / 3 + y / 3) % 2 == 0 { [0, 0, 0, 255] } else { [255, 255, 255, 255] })
        });
        studio.land("checker".to_owned(), checker, "checker.png".to_owned());
        let studio = Rc::new(RefCell::new(studio));
        studio.borrow_mut().land_brushes(brushes::read(&zyme_brush::bundles(&dir)));
        wire_brushes(&app, &studio);
        assert!(studio.borrow_mut().choose_tool(Tool::Erase));
        show(&app, &studio.borrow());
        let centre = |label: &str| {
            let found = ElementHandle::find_by_accessible_label(&app, label)
                .find(|element| element.size().width > 0.0)
                .unwrap_or_else(|| panic!("{label} shows"));
            let (at, size) = (found.absolute_position(), found.size());
            LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
        };
        let press = |position: LogicalPosition| {
            let button = PointerEventButton::Left;
            app.window().dispatch_event(WindowEvent::PointerMoved { position });
            app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
            app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
            slint::platform::update_timers_and_animations();
        };
        assert!(app.get_takes_tip());
        assert_eq!(app.get_tip_name(), "Round");
        assert!(!app.get_mask_tip());
        let names: Vec<String> = app.get_tips().iter().map(|tip| tip.name.to_string()).collect();
        assert_eq!(names, ["Round", "Half"]);

        press(centre("Round ▾"));
        press(centre("Half"));
        assert_eq!(app.get_tip_name(), "Half");
        assert!(app.get_mask_tip(), "Softness greys, Spacing shows");
        let brush = app.global::<ZBrush>();
        assert_eq!((brush.get_spacing(), brush.get_flow()), (25.0, 80.0), "Half's preset");
        assert!(!brush.get_tweaked());
        assert!(studio.borrow().canvas.tip().is_some());

        // The brush settings panel ([286], `@zyme`'s, as Z's) beside it:
        // what it shows is the brush's preset ([398]), a change is the
        // brush's for the session and written nowhere, and Back to preset
        // undoes it.
        assert_eq!((brush.get_follow(), brush.get_scatter()), (false, 0.0), "no dynamics in the preset");
        press(centre("Dynamics ▾"));
        press(centre("Follow stroke"));
        assert!(brush.get_follow(), "a mask tip has an angle to follow the stroke with");
        brush.set_spacing(4.0);
        brush.set_flow(40.0);
        brush.set_scatter(250.0);
        brush.set_angle_jitter(100.0);
        {
            let mut s = studio.borrow_mut();
            read_brush(&app, s.canvas.settings_mut());
            let kept = s.canvas.settings();
            assert_eq!((kept.spacing, kept.flow), (0.04, 0.4));
            let dynamics =
                zyme_canvas::Dynamics { follow: true, scatter: 2.5, angle_jitter: 1.0, ..Default::default() };
            assert_eq!(kept.dynamics, dynamics);
            assert!(s.keep_brush(), "Half is tweaked for the session");
            let stored = settings::read(&file).expect("promise.json");
            assert!(stored["brushes"]["erase"].get("follow").is_none(), "a tweak isn't kept in promise.json");
            // Blur has Round, with its own; Half chosen again after Round
            // comes back with its tweak.
            assert!(s.choose_tool(Tool::Blur));
            show(&app, &s);
            assert_eq!((brush.get_spacing(), brush.get_flow(), brush.get_follow()), (10.0, 100.0, false));
            assert!(!brush.get_tweaked());
            assert!(s.choose_tool(Tool::Erase));
            assert!(s.choose_tip(0) && s.choose_tip(1));
            show(&app, &s);
            assert_eq!((brush.get_spacing(), brush.get_flow(), brush.get_scatter()), (4.0, 40.0, 250.0));
            assert!(brush.get_tweaked());
        }
        press(centre("Back to preset"));
        assert_eq!(
            (brush.get_spacing(), brush.get_flow(), brush.get_follow(), brush.get_scatter(), brush.get_angle_jitter()),
            (25.0, 80.0, false, 0.0, 0.0),
            "Half's preset again"
        );
        assert!(!brush.get_tweaked());
        assert_eq!(studio.borrow().canvas.settings().dynamics, zyme_canvas::Dynamics::default());

        // Blur keeps its own (Round); Smudge takes none.
        assert!(studio.borrow_mut().choose_tool(Tool::Blur));
        show(&app, &studio.borrow());
        assert_eq!(app.get_tip_name(), "Round");
        assert!(studio.borrow_mut().choose_tool(Tool::Smudge));
        show(&app, &studio.borrow());
        assert!(!app.get_takes_tip());
        assert!(!studio.borrow_mut().choose_tip(1), "Smieer stays round");

        // Each strokes with it: half the dab only.
        let flat = |studio: &mut Studio| {
            studio.canvas.piece.redraw();
            studio.canvas.piece.flat().clone()
        };
        for (tool, x) in [(Tool::Blur, 700), (Tool::Noise, 800), (Tool::Erase, 900)] {
            let mut s = studio.borrow_mut();
            assert!(s.choose_tool(tool));
            assert!(s.choose_tip(1), "{} takes Half", tool.name());
            s.canvas.settings_mut().size = 40.0;
            let before = flat(&mut s);
            s.press(x as f32, 1000.0);
            s.release();
            let after = flat(&mut s);
            let mut white = (x - 16..=x - 4).flat_map(|px| (984..=1016).map(move |py| (px, py)));
            assert!(
                white.any(|(px, py)| after.get_pixel(px, py) != before.get_pixel(px, py)),
                "{}: the white half works",
                tool.name()
            );
            let black = (x + 6..=x + 16).flat_map(|px| (984..=1016).map(move |py| (px, py)));
            assert!(
                black.into_iter().all(|(px, py)| after.get_pixel(px, py) == before.get_pixel(px, py)),
                "{}: the black half doesn't",
                tool.name()
            );
        }
        studio.borrow_mut().keep_brush();

        // A restart: promise.json gives each tool its tip back.
        let mut again = brushes::Brushes::open(Some(file.clone()), &KINDS);
        again.land(brushes::read(&zyme_brush::bundles(&dir)));
        for kind in [Kind::Blur, Kind::Noise, Kind::Erase] {
            assert_eq!(again.name(kind), "Half", "{kind:?} keeps Half");
        }
        let stored = settings::read(&file).expect("promise.json");
        assert!(stored["brushes"].get("brush").is_none() && stored["brushes"].get("smudge").is_none());
        assert_eq!(
            (half("manifest.json"), half("mask.png"), half("dynamics.json")),
            untouched,
            "Promise never writes a brush"
        );

        // Gone, it's Round.
        std::fs::remove_dir_all(dir.join("half.zb")).expect("gone");
        let mut gone = brushes::Brushes::open(Some(file), &KINDS);
        gone.land(brushes::read(&zyme_brush::bundles(&dir)));
        assert_eq!(gone.name(Kind::Erase), brushes::ROUND);
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// A noisy opaque 300 × 240 picture in hand with Move up, at 1×.
    fn noisy_in_hand() -> (Studio, RgbaImage) {
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.canvas.camera.set_view(900.0, 800.0);
        studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
        // A hash of the place, as noise: every pixel unlike its neighbours.
        let pixels = RgbaImage::from_fn(300, 240, |x, y| {
            let v = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761);
            let [r, g, b, _] = v.to_le_bytes();
            image::Rgba([r, g ^ b, b, 255])
        });
        studio.land("noisy".to_owned(), pixels.clone(), String::new());
        assert!(studio.choose_tool(Tool::Move));
        (studio, pixels)
    }

    /// A click off the picture in hand puts Move's handles away, and then
    /// Move does nothing ([385], `zyme-canvas`'s rule): a drag on the
    /// picture leaves it where it was and the piece as it was. A
    /// double-click on the picture shows them again, and a drag moves it.
    #[test]
    fn move_does_nothing_while_its_handles_are_away() {
        let (mut studio, _) = noisy_in_hand();
        let rect = studio.canvas.piece.layer_rect();
        let centre = ((rect.x0 + 150) as f32, (rect.y0 + 120) as f32);
        let (sx, sy) = studio.canvas.camera.to_screen(centre.0, centre.1);
        let drag = |studio: &mut Studio, by: f32| {
            studio.pointer_down(sx, sy, false);
            studio.canvas.pointer_moved(sx + by / 2.0, sy);
            studio.canvas.pointer_moved(sx + by, sy);
            studio.pointer_up();
        };
        // The pasteboard, left of the canvas.
        let (px, py) = studio.canvas.camera.to_screen(-40.0, centre.1);
        studio.pointer_down(px, py, false);
        studio.pointer_up();
        assert!(studio.canvas.grips().is_none(), "the handles are put away");
        let unsaved = studio.canvas.piece.unsaved;
        let before = zyme_format::flatten(&studio.canvas.piece.doc);
        drag(&mut studio, 60.0);
        assert_eq!(studio.canvas.piece.layer_rect(), rect, "the picture stays");
        assert!(zyme_format::flatten(&studio.canvas.piece.doc) == before, "the piece is untouched");
        assert_eq!(studio.canvas.piece.unsaved, unsaved);
        assert!(studio.canvas.grips().is_none(), "a press doesn't show them");
        assert!(!studio.double_click(px, py), "nothing there");
        assert!(studio.double_click(sx, sy));
        assert!(studio.canvas.grips().is_some(), "a double-click on the picture shows them");
        drag(&mut studio, 60.0);
        let moved = studio.canvas.piece.layer_rect();
        assert_eq!((moved.x0, moved.y0), (rect.x0 + 60, rect.y0), "shown, a drag moves it");
    }

    /// Turns the picture in hand by `degrees` from a press 20 screen px
    /// out past its top right corner, through the window's pointer.
    fn turn(studio: &mut Studio, degrees: f32) {
        studio.hand_changed();
        let quad = studio.canvas.quad().expect("corners");
        let (cx, cy) = zyme_canvas::transform::centre(&quad);
        let (kx, ky) = quad[1];
        let reach = (kx - cx).hypot(ky - cy) + 20.0;
        let start = (ky - cy).atan2(kx - cx);
        let at = |s: &Studio, angle: f32| s.canvas.camera.to_screen(cx + reach * angle.cos(), cy + reach * angle.sin());
        let (sx, sy) = at(studio, start);
        studio.pointer_down(sx, sy, false);
        assert!(studio.canvas.turning(), "a press just outside the corner turns");
        for step in 1..=3 {
            let (x, y) = at(studio, start + (degrees * step as f32 / 3.0).to_radians());
            studio.canvas.pointer_moved(x, y);
            studio.canvas.frame();
        }
        studio.pointer_up();
    }

    /// The mean difference between neighbouring pixels over `area`.
    fn sharpness(pixels: &RgbaImage, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> f64 {
        let (mut sum, mut count) = (0u64, 0u64);
        for y in y0..y1 {
            for x in x0..x1 {
                let here = pixels.get_pixel(x, y).0;
                for there in [pixels.get_pixel(x + 1, y).0, pixels.get_pixel(x, y + 1).0] {
                    sum += (0..3).map(|c| u64::from(here[c].abs_diff(there[c]))).sum::<u64>();
                    count += 3;
                }
            }
        }
        sum as f64 / count as f64
    }

    /// Every transform resamples what's there ([206]): Move turns the
    /// picture in hand, and a 10° turn and a −10° turn leave it softer, as
    /// a resize up and down does, since no pose is kept between them.
    #[test]
    fn a_turn_there_and_back_leaves_the_picture_softer() {
        let (mut studio, source) = noisy_in_hand();
        let at = studio.canvas.piece.layer_rect();
        turn(&mut studio, 10.0);
        turn(&mut studio, -10.0);
        let now = studio.canvas.piece.layer_rect();
        let layer = studio.canvas.piece.layer().expect("in hand");
        let (ox, oy) = ((at.x0 - now.x0) as u32, (at.y0 - now.y0) as u32);
        let before = sharpness(&source, (40, 40, 260, 200));
        let after = sharpness(layer.pixels(), (ox + 40, oy + 40, ox + 260, oy + 200));
        assert!(after < before * 0.6, "softer: {after:.1} against {before:.1}");
        assert!(studio.in_hand() && studio.canvas.piece.doc.layers.len() == 2, "still in hand, the ground under it");
    }

    /// Mod + drag on a corner of the picture in hand distorts it; with
    /// nothing in hand the same press on the ground's corner pans, and
    /// the ground stays put.
    #[test]
    fn mod_on_a_corner_distorts_the_picture_in_hand_never_the_ground() {
        let (mut studio, _) = noisy_in_hand();
        let (x, y) = studio.canvas.quad().expect("corners")[0];
        let (sx, sy) = studio.canvas.camera.to_screen(x, y);
        studio.pointer_down(sx, sy, true);
        assert!(studio.canvas.posing() && !studio.canvas.panning(), "distorts");
        studio.canvas.pointer_moved(sx - 30.0, sy - 20.0);
        studio.canvas.frame();
        studio.pointer_up();
        let quad = studio.canvas.quad().expect("corners");
        assert!((quad[0].0 - (x - 30.0)).abs() < 0.5 && (quad[0].1 - (y - 20.0)).abs() < 0.5, "{quad:?}");

        assert!(studio.commit());
        let ground = studio.canvas.piece.doc.layers[0].pixels().clone();
        let (sx, sy) = studio.canvas.camera.to_screen(0.0, 0.0);
        studio.pointer_down(sx, sy, true);
        assert!(studio.canvas.panning() && !studio.canvas.posing(), "pans");
        studio.canvas.pointer_moved(sx + 30.0, sy + 20.0);
        studio.pointer_up();
        assert!(*studio.canvas.piece.doc.layers[0].pixels() == ground);
        assert!(studio.canvas.corners().is_empty(), "no turn cursor on the ground");
    }

    /// H and Shift + H (and Edit ▸ Flip) flip the picture in hand for
    /// good; with nothing in hand they say so and leave the ground.
    #[test]
    fn h_flips_the_picture_in_hand_and_never_the_ground() {
        let (mut studio, source) = noisy_in_hand();
        assert_eq!(studio.key(Action::Flip { across: true }), Then::Show);
        assert_eq!(studio.status, "Flipped horizontal.");
        let flipped = image::imageops::flip_horizontal(&source);
        assert!(studio.canvas.piece.layer().is_some_and(|layer| *layer.pixels() == flipped));
        assert_eq!(studio.menu("edit.flip-v"), Then::Show);
        assert_eq!(studio.status, "Flipped vertical.");
        assert!(studio.commit());
        let ground = studio.canvas.piece.doc.layers[0].pixels().clone();
        studio.key(Action::Flip { across: true });
        assert_eq!(studio.status, "Nothing in hand to flip.");
        assert!(*studio.canvas.piece.doc.layers[0].pixels() == ground);
    }

    /// Warp is one release ([206]): no lattice is kept, so the next press
    /// finds a straight one over the warped picture's bounds.
    #[test]
    fn a_second_warp_starts_from_a_straight_lattice() {
        let (mut studio, _) = noisy_in_hand();
        assert!(studio.choose_tool(Tool::Warp));
        let (x, y) = studio.canvas.nodes()[0];
        studio.press(x, y);
        studio.canvas.drag(x - 30.0, y - 20.0);
        studio.canvas.frame();
        studio.release();
        let rect = studio.canvas.piece.layer_rect();
        let nodes = studio.canvas.nodes();
        assert_eq!(nodes[0], (rect.x0 as f32, rect.y0 as f32), "straight over the warped bounds");
        assert_eq!(nodes[15], (rect.x1 as f32, rect.y1 as f32));
    }

    /// A varied picture, so every adjustment and effect shows.
    fn varied(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x + y) * 3 % 256) as u8, 255])
        })
    }

    /// Z's five, every one off 0.
    fn some_adjust() -> Adjust {
        Adjust { brightness: -20.0, contrast: 30.0, ..Adjust::hsl(60.0, -40.0, 20.0) }
    }

    /// ADJUST ([207]): live on the picture in hand while dragged, and let
    /// go, baked into its pixels for good, as Z's Rasterise bakes the same
    /// values, with no adjustment left on the layer; with nothing in hand,
    /// the ground. Driven through the window's callbacks: the pushes are
    /// 0 after ([236]).
    #[test]
    fn a_push_let_go_bakes_the_pixels_and_leaves_nothing() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(300, 200), "varied.png".to_owned());
        let studio = Rc::new(RefCell::new(studio));
        wire_adjust(&app, &studio);
        show(&app, &studio.borrow());
        assert!(app.get_adjusts_hand());
        // Z's way: the same values on the layer, rasterised.
        let mut z = studio.borrow().canvas.piece.layer().expect("in hand").clone();
        z.props.adjust = some_adjust();
        assert!(z.apply_adjust());

        let adjust = some_adjust();
        app.set_adjust_hue(adjust.hue);
        app.set_adjust_saturation(adjust.saturation);
        app.set_adjust_lightness(adjust.lightness);
        app.set_adjust_brightness(adjust.brightness);
        app.set_adjust_contrast(adjust.contrast);
        app.invoke_adjust_changed();
        {
            let s = studio.borrow();
            let layer = s.canvas.piece.layer().expect("in hand");
            assert_eq!(layer.props.adjust, adjust, "live while dragged");
            assert!(*layer.pixels() == varied(300, 200), "not baked yet");
        }
        app.invoke_adjust_released();
        for value in [
            app.get_adjust_hue(),
            app.get_adjust_saturation(),
            app.get_adjust_lightness(),
            app.get_adjust_brightness(),
            app.get_adjust_contrast(),
        ] {
            assert_eq!(value, 0.0, "no push left");
        }
        {
            let s = studio.borrow();
            let layer = s.canvas.piece.layer().expect("in hand");
            assert!(layer.props.adjust.is_none(), "nothing kept as a value");
            assert!(*layer.pixels() == *z.pixels(), "Z's Rasterise, byte for byte");
            assert_eq!(s.status, "Adjusted the picture in hand for good.");
        }

        // Nothing in hand: the ground.
        assert!(studio.borrow_mut().commit());
        show(&app, &studio.borrow());
        assert!(!app.get_adjusts_hand());
        let ground = studio.borrow().canvas.piece.doc.layers[0].pixels().clone();
        app.set_adjust_lightness(-50.0);
        app.invoke_adjust_changed();
        app.invoke_adjust_released();
        assert_eq!(app.get_adjust_lightness(), 0.0);
        let s = studio.borrow();
        let layer = &s.canvas.piece.doc.layers[0];
        assert!(layer.props.adjust.is_none());
        assert!(*layer.pixels() != ground, "the ground darkened");
        assert_eq!(s.status, "Adjusted the ground for good.");
    }

    /// Esc during an ADJUST drag backs out: the pixels as they were, the
    /// rest of the drag doing nothing and its release baking nothing. A
    /// commit (Enter, Save, an Import's arrival) mid-drag bakes it first,
    /// so no adjustment is ever written as a value.
    #[test]
    fn esc_backs_out_of_an_adjust_drag_and_a_commit_bakes_one() {
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(300, 200), "varied.png".to_owned());
        let before = studio.canvas.piece.layer().expect("in hand").pixels().clone();
        studio.canvas.piece.unsaved = false;
        assert!(studio.adjust_live(some_adjust()));
        assert!(studio.context(false, false, false).adjusting);
        assert_eq!(studio.key(Action::BackOutAdjust), Then::Show);
        assert_eq!(studio.status, "Backed out: nothing adjusted.");
        assert!(!studio.adjust_live(Adjust::hsl(90.0, 0.0, 0.0)), "the rest of the drag does nothing");
        assert!(!studio.adjust_let_go(), "its release bakes nothing");
        let layer = studio.canvas.piece.layer().expect("in hand");
        assert!(layer.props.adjust.is_none() && *layer.pixels() == before, "as it was");
        assert!(!studio.canvas.piece.unsaved, "and the piece too");

        // The next drag works again; Enter mid-drag bakes it, then commits.
        assert!(studio.adjust_live(Adjust::hsl(0.0, 0.0, -50.0)));
        studio.enter();
        assert!(!studio.adjust_let_go(), "baked already");
        let ground = &studio.canvas.piece.doc.layers[0];
        assert!(ground.props.adjust.is_none());
        assert!(ground.pixels().get_pixel(800, 1000)[0] < before.get_pixel(150, 100)[0], "baked darker");
        // On the ground, a save's commit bakes it: the piece holds no value.
        assert!(studio.adjust_live(Adjust::hsl(30.0, 0.0, 0.0)));
        assert!(!studio.commit(), "nothing in hand");
        assert!(studio.canvas.piece.doc.layers.iter().all(|layer| layer.props.adjust.is_none()));
    }

    /// ADJUST's rows are jog strips ([236]), driven by the pointer in a
    /// headless window: at rest no number; a press and a drag push by a
    /// unit a pixel, signed, shown beside the strip (+30, -12) and live on
    /// the picture in hand; past Z's range it's clamped (Hue ±180,
    /// Saturation ±100); the release bakes it and the strip is at rest
    /// again. Esc mid-push backs out: the strip at rest at once, the rest
    /// of the drag and its release doing nothing.
    #[test]
    fn adjust_rows_are_jog_strips_pushed_and_let_go() {
        use i_slint_backend_testing::ElementHandle;
        use slint::LogicalPosition;
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(300, 200), "varied.png".to_owned());
        let before = studio.canvas.piece.layer().expect("in hand").pixels().clone();
        let studio = Rc::new(RefCell::new(studio));
        wire_adjust(&app, &studio);
        show(&app, &studio.borrow());
        let strip = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .find(|element| element.size().width > 0.0 && element.accessible_value().is_some())
                .unwrap_or_else(|| panic!("the {label} strip shows"))
        };
        let number = |label: &str| strip(label).accessible_value().unwrap_or_default().to_string();
        let middle = |label: &str| {
            let found = strip(label);
            let (at, size) = (found.absolute_position(), found.size());
            // The strip itself: past the label's column, short of the number's.
            LogicalPosition::new(at.x + 72.0 + 10.0 + 20.0, at.y + size.height / 2.0)
        };
        let button = PointerEventButton::Left;
        let pointer = |event: WindowEvent| {
            app.window().dispatch_event(event);
            slint::platform::update_timers_and_animations();
        };
        let to = |from: LogicalPosition, dx: f32| LogicalPosition::new(from.x + dx, from.y);

        for label in ["Hue", "Saturation", "Lightness", "Brightness", "Contrast"] {
            assert_eq!(number(label), "", "{label}: no number at rest");
        }

        // Saturation pushed right 30 px, then left to -12: live, signed.
        let from = middle("Saturation");
        pointer(WindowEvent::PointerMoved { position: from });
        pointer(WindowEvent::PointerPressed { position: from, button });
        assert_eq!(number("Saturation"), "0", "held, no push yet");
        pointer(WindowEvent::PointerMoved { position: to(from, 30.0) });
        assert_eq!(number("Saturation"), "+30");
        assert_eq!(app.get_adjust_saturation(), 30.0);
        assert_eq!(studio.borrow().canvas.piece.layer().expect("in hand").props.adjust.saturation, 30.0, "live");
        pointer(WindowEvent::PointerMoved { position: to(from, -12.0) });
        assert_eq!(number("Saturation"), "-12");
        // Clamped at Z's ends.
        pointer(WindowEvent::PointerMoved { position: to(from, -400.0) });
        assert_eq!(number("Saturation"), "-100", "clamped");
        pointer(WindowEvent::PointerReleased { position: to(from, -400.0), button });
        assert_eq!(number("Saturation"), "", "at rest again");
        {
            let s = studio.borrow();
            let layer = s.canvas.piece.layer().expect("in hand");
            assert!(layer.props.adjust.is_none(), "nothing kept as a value");
            assert!(*layer.pixels() != before, "baked: greyed for good");
            assert_eq!(s.status, "Adjusted the picture in hand for good.");
        }
        let baked = studio.borrow().canvas.piece.layer().expect("in hand").pixels().clone();

        // Hue reaches ±180.
        let from = middle("Hue");
        pointer(WindowEvent::PointerMoved { position: from });
        pointer(WindowEvent::PointerPressed { position: from, button });
        pointer(WindowEvent::PointerMoved { position: to(from, 500.0) });
        assert_eq!(number("Hue"), "+180", "Hue's range");
        assert_eq!(studio.borrow().canvas.piece.layer().expect("in hand").props.adjust.hue, 180.0);

        // Esc backs out: the strip at rest at once, the rest of the drag and
        // its release doing nothing.
        assert_eq!(studio.borrow_mut().key(Action::BackOutAdjust), Then::Show);
        show(&app, &studio.borrow());
        assert_eq!(number("Hue"), "", "at rest at once");
        pointer(WindowEvent::PointerMoved { position: to(from, 40.0) });
        assert_eq!(number("Hue"), "", "the rest of the drag does nothing");
        pointer(WindowEvent::PointerReleased { position: to(from, 40.0), button });
        let s = studio.borrow();
        let layer = s.canvas.piece.layer().expect("in hand");
        assert!(layer.props.adjust.is_none() && *layer.pixels() == baked, "as it was before the push");
        assert_eq!(s.status, "Backed out: nothing adjusted.");
    }

    /// Image ▸ Blur… ([207]) commits the picture in hand and previews on
    /// the ground; Cancel puts the ground back byte for byte (the picture
    /// stays committed); Apply bakes it for good, no adjustment layer made,
    /// the pixels Z's flatten gives the same adjustment layer over it, and
    /// nothing takes it back.
    #[test]
    fn an_applied_blur_is_zs_and_cant_be_taken_back() {
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(SIZE.0, SIZE.1), "varied.png".to_owned());
        assert_eq!(studio.menu("image.blur"), Then::EffectSheet);
        assert!(!studio.in_hand(), "committed first");
        assert_eq!(
            studio.status,
            "Committed to the ground. Blur over the whole canvas: Apply bakes it into the ground."
        );
        let committed = studio.sheet.as_ref().expect("the sheet").held.clone();
        assert!(*studio.canvas.piece.doc.layers[0].pixels() != committed, "previewed at once");
        assert!(studio.context(false, false, false).effect_sheet);
        // Modal: no menu, no drop.
        assert_eq!(studio.menu("file.new"), Then::Nothing);
        assert_eq!(studio.dropped(Vec::new(), 0, (0, 0)), 0);
        assert_eq!(studio.status, "Nothing added: Apply or Cancel the Blur sheet first.");
        assert_eq!(studio.key(Action::CancelEffect), Then::Show);
        assert!(studio.sheet.is_none());
        assert!(*studio.canvas.piece.doc.layers[0].pixels() == committed, "the ground as it was");
        assert_eq!(studio.status, "Blur cancelled: the ground is as it was.");

        assert_eq!(studio.menu("image.blur"), Then::EffectSheet);
        assert!(studio.effect_values([30.0, 0.0, 0.0]));
        // Z's way: the ground under a Blur layer of 30 over the whole canvas, flattened.
        let mut doc = zyme_format::Document::new(SIZE.0, SIZE.1);
        doc.layers.push(Layer::new(GROUND, committed.clone()));
        let mut over = Layer::adjustment("Blur", Effect::Blur { radius: 30.0 }, SIZE.0, SIZE.1);
        if let Some(mask) = &mut over.mask {
            *mask = zyme_format::Mask::new(0, 0, image::GrayImage::from_pixel(SIZE.0, SIZE.1, image::Luma([255])), 255);
        }
        doc.layers.push(over);
        let z = zyme_format::flatten(&doc);
        assert_eq!(studio.key(Action::ApplyEffect), Then::Show);
        assert_eq!(studio.status, "Blur applied to the ground.");
        let piece = &studio.canvas.piece;
        assert_eq!(piece.doc.layers.len(), 1, "no adjustment layer");
        assert!(piece.doc.layers.iter().all(|layer| !layer.is_adjustment() && layer.props.adjust.is_none()));
        assert!(*piece.doc.layers[0].pixels() == z, "Z's flatten, byte for byte");
        assert!(!studio.canvas.adjustments);
        assert!(!studio.canvas.undo(), "no taking it back");
        assert!(*studio.canvas.piece.doc.layers[0].pixels() == z);
    }

    /// Noise and Hue/Saturation open with their own settings, Z's; one
    /// that changes nothing applied leaves the piece as it was.
    #[test]
    fn noise_and_hue_saturation_sheets_take_their_settings() {
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(400, 400), "varied.png".to_owned());
        assert!(studio.commit());
        studio.canvas.piece.unsaved = false;
        assert!(studio.open_effect(Whole::Hsv, 0));
        assert!(!studio.canvas.piece.unsaved, "Hue/Saturation opens at 0: nothing changed");
        let held = studio.sheet.as_ref().expect("the sheet").held.clone();
        assert!(*studio.canvas.piece.doc.layers[0].pixels() == held);
        assert!(!studio.apply_effect());
        assert_eq!(studio.status, "Hue/Saturation changed nothing.");
        assert!(!studio.canvas.piece.unsaved);

        assert!(studio.open_effect(Whole::Noise, 7));
        assert!(matches!(studio.sheet.as_ref().map(|sheet| sheet.effect), Some(Effect::Noise { size: 1, .. })));
        assert!(studio.effect_values([50.0, 4.0, 0.0]));
        assert!(matches!(
            studio.sheet.as_ref().map(|sheet| sheet.effect),
            Some(Effect::Noise { amount, size: 4, seed: 7 }) if amount == 0.5
        ));
        assert!(studio.apply_effect());
        assert!(*studio.canvas.piece.doc.layers[0].pixels() != held, "grained");
        assert!(studio.canvas.piece.unsaved);
        // Not while a picture is being read.
        studio.importing = true;
        assert!(!studio.open_effect(Whole::Blur, 0));
        assert!(studio.sheet.is_none());
    }

    /// A lasso traced on the canvas, freehand, through canvas points.
    fn lasso(studio: &mut Studio, points: &[(f32, f32)]) {
        assert!(studio.pick(Member::Lasso));
        let (first, rest) = points.split_first().expect("a point");
        studio.press(first.0, first.1);
        for &(x, y) in rest {
            studio.canvas.drag(x, y);
        }
        studio.canvas.drag(first.0, first.1);
        studio.release();
    }

    /// The square 720..780 × 920..980, inside the picture a test lands
    /// (700..900 × 900..1100).
    const SQUARE: [(f32, f32); 4] = [(720.0, 920.0), (780.0, 920.0), (780.0, 980.0), (720.0, 980.0)];

    /// The alpha of layer `index` at canvas point (`x`, `y`); 0 off it.
    fn alpha(studio: &Studio, index: usize, x: i32, y: i32) -> u8 {
        let layer = &studio.canvas.piece.doc.layers[index];
        let (lx, ly) = (x - layer.props.x, y - layer.props.y);
        let (width, height) = layer.pixels().dimensions();
        if lx < 0 || ly < 0 || lx >= width as i32 || ly >= height as i32 {
            return 0;
        }
        layer.pixels().get_pixel(lx as u32, ly as u32)[3]
    }

    /// A key as the window's dispatcher takes it, done.
    fn key_down(studio: &mut Studio, press: zyme_canvas::keys::KeyPress) -> Then {
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("a key Promise binds");
        studio.key(action)
    }

    fn delete() -> zyme_canvas::keys::KeyPress {
        zyme_canvas::keys::KeyPress { text: char::from(slint::platform::Key::Delete).to_string(), ..Default::default() }
    }

    fn mod_key(text: &str, shift: bool) -> zyme_canvas::keys::KeyPress {
        zyme_canvas::keys::KeyPress { text: text.into(), command: true, shift, ..Default::default() }
    }

    /// Select ([208]): a lassoed part of the picture in hand, deleted by
    /// Delete, for good; the picture stays in hand. With nothing selected
    /// Delete throws the picture away, as before.
    #[test]
    fn delete_clears_a_lassoed_part_of_the_picture_in_hand() {
        let mut studio = studio_with_a_layer();
        lasso(&mut studio, &SQUARE);
        assert!(studio.canvas.selection().is_some(), "lassoed");
        assert_eq!(studio.canvas.tool(), Tool::Select(Member::Lasso));
        assert_eq!(key_down(&mut studio, delete()), Then::Show);
        assert_eq!(alpha(&studio, 1, 750, 950), 0, "cleared inside");
        assert_eq!(alpha(&studio, 1, 850, 1050), 255, "kept outside");
        assert!(studio.in_hand(), "still in hand");
        assert!(studio.status.starts_with("Cleared what's selected of the picture in hand"), "{}", studio.status);
        // Deselected, Delete throws it away.
        key_down(&mut studio, mod_key("d", false));
        assert!(studio.canvas.selection().is_none());
        key_down(&mut studio, delete());
        assert!(!studio.in_hand(), "thrown away");
        // Nothing in hand, a selection clears the ground.
        land(&mut studio, [90, 90, 90, 255], 200);
        assert!(studio.commit());
        key_down(&mut studio, mod_key("D", true));
        assert!(studio.canvas.selection().is_some(), "reselected");
        key_down(&mut studio, delete());
        assert_eq!(alpha(&studio, 0, 750, 950), 0);
        assert_eq!(alpha(&studio, 0, 850, 1050), 255);
    }

    /// Cut (Mod + X) lifts what's selected out as the new picture in hand,
    /// where it was, and commits what was in hand without it ([208]).
    #[test]
    fn cut_lifts_a_lassoed_part_into_hand_and_commits_the_rest() {
        let mut studio = studio_with_a_layer();
        lasso(&mut studio, &SQUARE);
        key_down(&mut studio, mod_key("x", false));
        assert_eq!(studio.status, "Cut into hand: the rest of the picture committed to the ground.");
        let layers = &studio.canvas.piece.doc.layers;
        assert_eq!(layers.len(), 2, "the ground and the cut in hand");
        assert_eq!(layers[1].props.name, "test", "it keeps the picture's name");
        let (x, y) = (layers[1].props.x, layers[1].props.y);
        assert!((719..=721).contains(&x) && (919..=921).contains(&y), "where it was: {x}, {y}");
        assert_eq!(alpha(&studio, 1, 750, 950), 255, "in hand");
        assert_eq!(alpha(&studio, 0, 750, 950), 0, "not in the ground");
        assert_eq!(ground(&studio).pixels().get_pixel(850, 1050).0, [90, 90, 90, 255], "the rest committed");
        assert!(studio.canvas.selection().is_none(), "dropped: Reselect brings it back");
        // Nothing selected: nothing to cut.
        assert!(!studio.cut());
        assert_eq!(studio.status, "Nothing is selected: nothing to cut.");
        // From the ground, with nothing in hand.
        studio.enter();
        key_down(&mut studio, mod_key("D", true));
        assert!(studio.cut());
        assert_eq!(studio.canvas.piece.doc.layers[1].props.name, CUT_FROM_GROUND);
        assert_eq!(alpha(&studio, 0, 750, 950), 0, "out of the ground");
        assert_eq!(alpha(&studio, 1, 750, 950), 255, "into hand");
    }

    /// With a selection the brushes and ADJUST reach only inside it
    /// ([208]); the picture's pixels outside are as they were.
    #[test]
    fn brushes_and_adjust_reach_only_inside_the_selection() {
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(200, 200), "varied.png".to_owned());
        let before = studio.canvas.piece.doc.layers[1].pixels().clone();
        let (x0, y0) = (studio.canvas.piece.doc.layers[1].props.x, studio.canvas.piece.doc.layers[1].props.y);
        lasso(&mut studio, &SQUARE);
        let inside = |studio: &Studio| {
            let pixels = studio.canvas.piece.doc.layers[1].pixels();
            (725..775).any(|x| {
                pixels.get_pixel((x - x0) as u32, (950 - y0) as u32)
                    != before.get_pixel((x - x0) as u32, (950 - y0) as u32)
            })
        };
        let outside = |studio: &Studio| {
            let pixels = studio.canvas.piece.doc.layers[1].pixels();
            pixels.enumerate_pixels().any(|(x, y, pixel)| {
                let (cx, cy) = (x as i32 + x0, y as i32 + y0);
                let selected = studio.canvas.selection().is_some_and(|selection| selection.at(cx, cy) > 0);
                !selected && pixel != before.get_pixel(x, y)
            })
        };
        assert!(studio.choose_tool(Tool::Erase));
        stroke(&mut studio, (700.0, 950.0), (800.0, 950.0));
        assert!(inside(&studio), "erased inside");
        assert!(!outside(&studio), "nothing outside");

        // ADJUST: live inside, baked at the release, back at 0.
        let adjust = Adjust { lightness: 60.0, ..Adjust::default() };
        assert!(studio.adjust_live(adjust));
        assert!(!outside(&studio), "live only inside");
        assert!(studio.adjust_let_go());
        assert_eq!(studio.status, "Adjusted what's selected of the picture in hand for good.");
        assert!(studio.canvas.piece.doc.layers[1].props.adjust.is_none(), "no value kept");
        assert!(!outside(&studio));
        // Backed out of, it leaves the picture as it was.
        let baked = studio.canvas.piece.doc.layers[1].pixels().clone();
        assert!(studio.adjust_live(Adjust { hue: 90.0, ..Adjust::default() }));
        studio.back_out_adjust();
        assert!(*studio.canvas.piece.doc.layers[1].pixels() == baked);
        assert!(!studio.adjust_let_go());
    }

    /// Cut out subject ([208]): what the model doesn't find is erased from
    /// the picture in hand, for good; a picture replaced meanwhile isn't
    /// touched. The model is a stand-in that finds the left half.
    #[test]
    fn cut_out_subject_leaves_only_the_subjects_pixels() {
        let left_half = |image: &RgbaImage| {
            let width = image.width();
            Ok(GrayImage::from_fn(width, image.height(), |x, _| image::Luma([if x < width / 2 { 255 } else { 0 }])))
        };
        let mut studio = Studio::new(None, Remembered::open(None));
        assert!(studio.cut_out().is_none(), "nothing in hand");
        assert_eq!(studio.status, "Nothing in hand to cut out.");
        land(&mut studio, [90, 90, 90, 255], 200);
        let job = studio.cut_out().expect("a job");
        assert!(studio.cutting.is_some());
        let done = job.run(left_half);
        assert!(studio.cut_done(done, studio.hands));
        assert!(studio.cutting.is_none());
        assert_eq!(alpha(&studio, 1, 750, 1000), 255, "the subject kept");
        assert_eq!(alpha(&studio, 1, 850, 1000), 0, "the rest erased");
        assert!(studio.status.starts_with("Cut out the subject"), "{}", studio.status);

        // A picture flipped (or replaced) while cutting out: nothing erased.
        let job = studio.cut_out().expect("a job");
        let hand = studio.hands;
        assert!(studio.flip(true));
        let pixels = studio.canvas.piece.doc.layers[1].pixels().clone();
        assert!(!studio.cut_done(job.run(left_half), hand));
        assert!(*studio.canvas.piece.doc.layers[1].pixels() == pixels);
        // Nothing found: nothing erased.
        let job = studio.cut_out().expect("a job");
        assert!(!studio.cut_done(job.run(|image| Ok(GrayImage::new(image.width(), image.height()))), studio.hands));
        assert!(studio.status.starts_with("No subject found"));
    }

    /// Q takes Select up at the kind last used, Q again the next kind, and
    /// the bar has one Select slot; Shift + F6 asks for the feather.
    #[test]
    fn q_picks_selects_kinds_and_shift_f6_asks_for_the_feather() {
        let mut studio = studio_with_a_layer();
        let q = zyme_canvas::keys::KeyPress { text: "q".into(), ..Default::default() };
        key_down(&mut studio, q.clone());
        assert_eq!(studio.canvas.tool(), Tool::Select(select::DEFAULT));
        key_down(&mut studio, q.clone());
        assert_eq!(studio.member(), Some(select::DEFAULT.cycled(false)));
        assert!(studio.pick(Member::Ellipse));
        assert_eq!(studio.canvas.marquee.shape, zyme_canvas::Shape::Ellipse);
        assert!(studio.choose_tool(Tool::Blur));
        assert!(studio.choose_tool(Tool::Select(select::DEFAULT)), "the slot");
        assert_eq!(studio.member(), Some(Member::Ellipse), "at the kind last used");
        assert_eq!(studio.toolbar.shown().filter(|tool| tool.member().is_some()).count(), 1);
        // Feather asks first, with something selected.
        let f6 = zyme_canvas::keys::KeyPress {
            text: char::from(slint::platform::Key::F6).to_string(),
            shift: true,
            ..Default::default()
        };
        assert_eq!(key_down(&mut studio, f6.clone()), Then::Show, "nothing selected: it says so");
        assert_eq!(studio.status, "Nothing is selected.");
        key_down(&mut studio, mod_key("a", false));
        assert_eq!(key_down(&mut studio, f6), Then::FeatherSheet(true));
        lasso(&mut studio, &SQUARE);
        let before = studio.canvas.selection().map(|selection| selection.mask().clone());
        assert!(studio.feather_by(8.0));
        assert_eq!(studio.canvas.feather, 8.0, "offered next time");
        assert!(studio.canvas.selection().map(|selection| selection.mask().clone()) != before, "feathered");
    }

    /// The options bar shows Select's kinds and options, Z's, and the Select
    /// menu's items reach the studio by id.
    #[test]
    fn the_window_shows_select_and_its_menu() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut studio = studio_with_a_layer();
        assert!(studio.pick(Member::Wand));
        show(&app, &studio);
        assert_eq!(app.get_select_kind(), "Magic wand");
        assert!(app.get_wand() && app.get_region());
        assert!(!app.get_has_selection());
        assert_eq!(slint::Model::row_count(&app.get_select_members()), select::MEMBERS.len());
        assert_eq!(studio.menu("select.all"), Then::Show);
        show(&app, &studio);
        assert!(app.get_has_selection());
        assert_eq!(studio.menu("select.feather"), Then::FeatherSheet(true));
        assert_eq!(studio.menu("select.cut-out"), Then::CutOut);
        assert_eq!(studio.menu("edit.clear"), Then::Show);
        assert_eq!(alpha(&studio, 1, 800, 1000), 0, "Clear: everything selected cleared");
        assert!(studio.choose_tool(Tool::Blur));
        show(&app, &studio);
        assert_eq!(app.get_select_kind(), "");
    }

    /// A selection's mask over the canvas, fully selecting the square
    /// `x0..x1` × `y0..y1`.
    fn square_mask(x0: u32, x1: u32, y0: u32, y1: u32) -> GrayImage {
        GrayImage::from_fn(SIZE.0, SIZE.1, |x, y| {
            image::Luma([if (x0..x1).contains(&x) && (y0..y1).contains(&y) { 255 } else { 0 }])
        })
    }

    /// Export picture as PNG ([224], Z's Export layer as PNG): the picture
    /// in hand, trimmed, with alpha, into the output folder, named after
    /// it; with a selection, what's selected of it. Nothing is committed.
    /// With nothing in hand it says so and the menu item is greyed.
    #[test]
    fn export_picture_writes_the_picture_in_hand_and_keeps_it() {
        let (config, dir) = scratch("export-picture");
        let (io, _) = config.join(SLUG, true);
        let mut studio = Studio::new(Some(io), Remembered::open(None));
        land(&mut studio, [0, 0, 255, 255], 200);
        assert_eq!(studio.menu("file.export-picture"), Then::ExportPicture);
        let job = studio.export_picture("20261110-120000".to_owned()).expect("a job");
        assert!(studio.in_hand(), "it stays in hand");
        assert!(studio.export_picture("20261110-120001".to_owned()).is_none(), "one at a time");
        let written = job.run();
        studio.exported(written.clone());
        let path = written.expect("written");
        assert_eq!(path, dir.join("Promise/test-20261110-120000.png"));
        let png = image::open(&path).expect("a PNG").to_rgba8();
        assert_eq!(png.dimensions(), (200, 200), "the picture, trimmed");
        assert_eq!(png.get_pixel(0, 0).0, [0, 0, 255, 255]);

        // A selection inside it (700..900 × 900..1100): what's selected.
        assert!(studio.canvas.select(square_mask(720, 780, 920, 980), Combine::Replace));
        let job = studio.export_picture("20261110-120002".to_owned()).expect("a job");
        let path = job.run().expect("written");
        studio.exported(Ok(path.clone()));
        assert_eq!(image::open(&path).expect("a PNG").to_rgba8().dimensions(), (60, 60));
        assert!(studio.in_hand() && studio.canvas.piece.doc.layers[1].pixels().dimensions() == (200, 200));
        // One off the picture writes nothing.
        assert!(studio.canvas.select(square_mask(0, 10, 0, 10), Combine::Replace));
        assert!(studio.export_picture("20261110-120003".to_owned()).is_none());
        assert!(studio.status.contains("shows in the selection"), "{}", studio.status);

        studio.throw_away();
        assert!(studio.export_picture("20261110-120004".to_owned()).is_none());
        assert_eq!(studio.status, "Nothing in hand to export.");
        let window = include_str!("../ui/app.slint");
        assert!(window.contains(r#"id: "file.export-picture", label: "Export picture as PNG", shortcut: root.mod-name + "+Alt+Shift+W", enabled: root.in-hand"#));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Mod + drag on the picture in hand with Move lifts it out as the
    /// PNG Export picture as PNG writes ([224], Z's [117]), always a copy:
    /// it stays in hand. Mod on a corner still distorts, off the picture it
    /// still pans, and with nothing in hand there's nothing to lift.
    #[test]
    fn a_mod_drag_on_the_picture_in_hand_lifts_it_out() {
        let (mut studio, source) = noisy_in_hand();
        let names = |paths: &[PathBuf]| -> Vec<String> {
            paths.iter().map(|path| path.file_name().expect("name").to_string_lossy().into_owned()).collect()
        };
        // The 300 × 240 picture lands centred: 650..950 × 880..1120.
        let (sx, sy) = studio.canvas.camera.to_screen(800.0, 1000.0);
        let Down::Lifted(paths, _) = studio.pointer_down(sx, sy, true) else { panic!("a lift") };
        assert!(!studio.canvas.pressing() && !studio.canvas.panning(), "nothing else started");
        assert_eq!(names(&paths), ["noisy.png"]);
        studio.drag_began();
        assert!(!studio.status.starts_with("Couldn't"), "{}", studio.status);
        let carried = image::open(&paths[0]).expect("offered").to_rgba8();
        assert!(carried == source, "the picture as it is");
        studio.outbox.ended(true);
        studio.pointer_up();
        assert!(studio.in_hand(), "a copy: it stays in hand");
        assert!(*studio.canvas.piece.doc.layers[1].pixels() == source);
        assert!(paths[0].exists(), "a file that left stays while Promise is open");

        // With a selection, what's selected of it.
        assert!(studio.canvas.select(square_mask(700, 760, 900, 940), Combine::Replace));
        let (sx, sy) = studio.canvas.camera.to_screen(720.0, 920.0);
        let Down::Lifted(paths, _) = studio.pointer_down(sx, sy, true) else { panic!("a lift") };
        studio.drag_began();
        assert_eq!(image::open(&paths[0]).expect("offered").to_rgba8().dimensions(), (60, 40));
        studio.outbox.ended(false);
        assert!(!paths[0].exists(), "let go inside Promise, it goes");
        assert!(studio.select(SelectKey::Deselect));

        // Mod on a corner distorts, as before ([206]).
        let (x, y) = studio.canvas.quad().expect("corners")[0];
        let (sx, sy) = studio.canvas.camera.to_screen(x, y);
        assert!(matches!(studio.pointer_down(sx, sy, true), Down::Canvas));
        assert!(studio.canvas.posing(), "distorts");
        studio.canvas.pointer_moved(sx, sy);
        studio.pointer_up();
        // Off the picture Mod pans, and without Mod Move moves it.
        let (sx, sy) = studio.canvas.camera.to_screen(100.0, 100.0);
        assert!(matches!(studio.pointer_down(sx, sy, true), Down::Canvas));
        assert!(studio.canvas.panning());
        studio.pointer_up();
        let (sx, sy) = studio.canvas.camera.to_screen(800.0, 1000.0);
        assert!(matches!(studio.pointer_down(sx, sy, false), Down::Canvas));
        assert!(studio.canvas.pressing() && !studio.canvas.panning(), "a move");
        studio.pointer_up();

        // Nothing in hand: Mod pans.
        assert!(studio.commit());
        assert!(matches!(studio.pointer_down(sx, sy, true), Down::Canvas));
        assert!(studio.canvas.panning());
        studio.pointer_up();
        let dir = studio.outbox.dir().to_owned();
        drop(studio);
        assert!(!dir.exists(), "Promise closing takes the lot");
    }

    /// `zyme-promise PICTURE` ([224]): the picture lands in hand on the
    /// empty canvas as a drop at its centre would, its path its lineage; a
    /// `.zyme` lands flattened; a file Promise can't read says so.
    #[test]
    fn opened_on_a_picture_it_lands_in_hand() {
        let (_, dir) = scratch("opened");
        let path = png(&dir, "red.png", [255, 0, 0, 255]);
        assert_eq!(
            named_picture(["--x", path.to_str().expect("utf-8")].into_iter().map(Into::into)),
            Some(path.clone())
        );
        let mut studio = Studio::new(None, Remembered::open(None));
        let (pictures, skipped) = piece::read_dropped(std::slice::from_ref(&path), SIZE);
        assert_eq!(skipped, 0);
        studio.opened(pictures, &path);
        assert!(studio.in_hand());
        let layer = &studio.canvas.piece.doc.layers[1];
        let (width, height) = layer.pixels().dimensions();
        let centre = (layer.props.x + (width / 2) as i32, layer.props.y + (height / 2) as i32);
        assert_eq!(centre, (800, 1000), "fitted as a drop is, and centred");
        assert_eq!(layer.props.derived_from.as_deref(), path.to_str());

        let mut doc = zyme_format::Document::new(40, 50);
        doc.layers.push(zyme_format::Layer::new("red", RgbaImage::from_pixel(40, 50, image::Rgba([255, 0, 0, 255]))));
        doc.layers.push(zyme_format::Layer::new("blue", RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 255, 255]))));
        let piece_path = dir.join("old.zyme");
        zyme_format::save_as(&piece_path, &mut doc).expect("save");
        let mut studio = Studio::new(None, Remembered::open(None));
        let (pictures, _) = piece::read_dropped(std::slice::from_ref(&piece_path), SIZE);
        studio.opened(pictures, &piece_path);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "the ground and one picture in hand");
        let layer = &studio.canvas.piece.doc.layers[1];
        assert_eq!(layer.pixels().get_pixel(0, 0).0, [0, 0, 255, 255], "flattened");
        let (width, height) = layer.pixels().dimensions();
        assert_eq!(layer.pixels().get_pixel(width - 1, height - 1).0, [255, 0, 0, 255]);

        let notes = dir.join("notes.txt");
        std::fs::write(&notes, "not a picture").expect("notes");
        let mut studio = Studio::new(None, Remembered::open(None));
        let (pictures, _) = piece::read_dropped(std::slice::from_ref(&notes), SIZE);
        studio.opened(pictures, &notes);
        assert!(!studio.in_hand());
        assert_eq!(studio.status, "Couldn't open notes.txt: Promise can't read it.");
        let desktop = include_str!("../zyme-promise.desktop");
        assert!(desktop.contains("Exec=zyme-promise %f"));
        assert!(!desktop.contains("MimeType"), "Promise is the default for nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Shape ([225]) placed over the picture in hand: U, then `primitive`
    /// chosen in the picker and dragged out over 720..780 × 920..980.
    fn place_shape(studio: &mut Studio, primitive: zyme_canvas::Primitive) {
        let u = zyme_canvas::keys::KeyPress { text: "u".into(), ..Default::default() };
        assert_eq!(key_down(studio, u), Then::Show);
        assert_eq!(studio.canvas.tool(), Tool::Shape);
        let index = zyme_canvas::Primitive::ALL.iter().position(|&each| each == primitive).expect("a primitive");
        assert!(studio.choose_shape(index));
        stroke(studio, (720.0, 920.0), (780.0, 980.0));
        assert!(studio.canvas.placed(), "{primitive:?} placed");
    }

    fn enter_key(shift: bool, command: bool) -> zyme_canvas::keys::KeyPress {
        zyme_canvas::keys::KeyPress {
            text: char::from(slint::platform::Key::Return).to_string(),
            shift,
            command,
            ..Default::default()
        }
    }

    /// Shape as a cutter ([225]): a rectangle placed over the picture in
    /// hand, Enter commits it to the selection and not the picture (still
    /// in hand), and Cut lifts that piece into hand, committing the rest.
    /// Enter with nothing placed commits the picture again.
    #[test]
    fn a_shape_cuts_a_piece_of_the_picture_in_hand_into_hand() {
        let mut studio = studio_with_a_layer();
        studio.canvas.camera.set_view(900.0, 800.0);
        place_shape(&mut studio, zyme_canvas::Primitive::Rectangle);
        let expected = studio.canvas.placement().expect("placed").mask(studio.canvas.piece.size());
        assert_eq!(key_down(&mut studio, enter_key(false, false)), Then::Show);
        assert!(!studio.canvas.placed());
        assert_eq!(studio.canvas.selection().expect("selected").mask(), &expected);
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "Enter took the shape, not the picture");
        assert!(studio.in_hand());
        key_down(&mut studio, mod_key("x", false));
        let layers = &studio.canvas.piece.doc.layers;
        assert_eq!(layers.len(), 2, "the ground and the cut in hand");
        assert_eq!(alpha(&studio, 1, 750, 950), 255, "the piece in hand");
        assert_eq!(alpha(&studio, 1, 850, 1050), 0, "only the piece");
        assert_eq!(alpha(&studio, 0, 750, 950), 0, "cut out of the picture");
        assert_eq!(ground(&studio).pixels().get_pixel(850, 1050).0, [90, 90, 90, 255], "the rest committed");
        // Nothing placed: Enter commits the cut.
        assert_eq!(key_down(&mut studio, enter_key(false, false)), Then::Show);
        assert!(!studio.in_hand());
        assert_eq!(studio.status, "Committed to the ground.");
    }

    /// A circle placed and committed, Shift + Enter adding a second, then
    /// Delete clears both of the picture in hand for good; the picture stays
    /// in hand. Esc drops a placed shape and leaves the selection.
    #[test]
    fn a_shape_deletes_a_piece_of_the_picture_in_hand() {
        let mut studio = studio_with_a_layer();
        studio.canvas.camera.set_view(900.0, 800.0);
        place_shape(&mut studio, zyme_canvas::Primitive::Circle);
        key_down(&mut studio, enter_key(false, false));
        stroke(&mut studio, (820.0, 1020.0), (880.0, 1080.0));
        key_down(&mut studio, enter_key(true, false));
        assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "still in hand");
        key_down(&mut studio, delete());
        assert_eq!(alpha(&studio, 1, 750, 950), 0, "the first piece cleared");
        assert_eq!(alpha(&studio, 1, 850, 1050), 0, "the one added cleared");
        assert_eq!(alpha(&studio, 1, 800, 1000), 255, "between them, kept");
        assert!(studio.in_hand(), "the picture stays in hand");
        // Mod + Enter takes a shape away; Esc drops one.
        stroke(&mut studio, (720.0, 920.0), (780.0, 980.0));
        key_down(&mut studio, enter_key(false, true));
        assert!(!studio.canvas.selection().is_some_and(|selection| selection.at(750, 950) > 0), "subtracted");
        stroke(&mut studio, (720.0, 920.0), (780.0, 980.0));
        let esc = zyme_canvas::keys::KeyPress {
            text: char::from(slint::platform::Key::Escape).to_string(),
            ..Default::default()
        };
        key_down(&mut studio, esc);
        assert!(!studio.canvas.placed() && studio.canvas.selection().is_some());
        assert!(studio.in_hand());
    }

    /// Shape from layer alpha and from selection ([225], Z's): a `.zb` in the
    /// library (`~/Zyme/shapes`, Z's), named after the picture in hand or the
    /// ground, chosen in the picker; and the window shows the picker.
    #[test]
    fn new_shapes_go_into_zs_library_and_the_window_shows_the_picker() {
        let (config, dir) = scratch("shapes");
        let (io, _) = config.join(SLUG, true);
        let mut studio = Studio::new(Some(io), Remembered::open(None));
        let library = dir.join("Zyme").join(shapes::FOLDER);
        assert_eq!(studio.shapes.dir(), Some(library.as_path()));
        land(&mut studio, [90, 90, 90, 255], 200);
        assert!(studio.choose_tool(Tool::Shape));
        let primitives = studio.shapes.len();
        assert_eq!(primitives, zyme_canvas::Primitive::ALL.len());
        assert!(studio.shape_from(shapes::Source::Alpha), "{}", studio.status);
        let saved = zyme_brush::load(&library.join("test.zb")).expect("a .zb in the library");
        assert_eq!((saved.mask.width, saved.mask.height), (200, 200));
        assert_eq!(studio.shapes.chosen(), primitives, "the new shape is chosen");
        assert!(!studio.shape_from(shapes::Source::Selection));
        assert_eq!(studio.status, "Nothing is selected.");
        studio.enter();
        assert!(studio.shape_from(shapes::Source::Alpha), "{}", studio.status);
        assert!(library.join("Ground.zb").exists(), "named after the ground");

        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        show(&app, &studio);
        assert!(app.get_shape());
        assert_eq!(slint::Model::row_count(&app.get_shape_tiles()), primitives + 2);
        assert_eq!(app.get_shape_name(), "Ground");
        assert!(selector_hint(Kind::Shape, Trace::Freehand).starts_with("Drag out a shape"));
        assert!(studio.choose_tool(Tool::Blur));
        show(&app, &studio);
        assert!(!app.get_shape());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The commitment line ([237]): the words the strip shows, if any.
    fn line(studio: &Studio) -> Option<String> {
        studio.commitment.as_ref().map(Commitment::line)
    }

    /// A picture named `name` lands in hand, as an import does.
    fn land_named(studio: &mut Studio, name: &str) {
        studio.land(
            name.to_owned(),
            RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
            "x.png".to_owned(),
        );
    }

    /// Each commitment names itself on the line and replaces the last;
    /// a new piece shows none ([237]).
    #[test]
    fn every_commitment_sets_the_line_and_the_next_replaces_it() {
        let mut studio = Studio::new(None, Remembered::open(None));
        assert_eq!(line(&studio), None, "a new piece shows none");
        land_named(&mut studio, "first");
        assert_eq!(line(&studio), None, "a picture landing on an empty hand commits nothing");

        // Enter.
        studio.enter();
        assert_eq!(line(&studio).as_deref(), Some("Committed first to the ground."));
        // An import's commit on the way.
        land_named(&mut studio, "second");
        land_named(&mut studio, "third");
        assert_eq!(line(&studio).as_deref(), Some("Committed second to the ground."));
        // A drop's.
        let drop = piece::Dropped {
            name: "dropped".to_owned(),
            pixels: RgbaImage::from_pixel(20, 20, image::Rgba([0, 0, 0, 255])),
            derived_from: "dropped.png".to_owned(),
        };
        assert_eq!(studio.dropped(vec![drop], 0, (800, 1000)), 1);
        assert_eq!(line(&studio).as_deref(), Some("Committed third to the ground."));

        // A flip, then the throw.
        assert!(studio.flip(true));
        assert_eq!(line(&studio).as_deref(), Some("Flipped dropped horizontal."));
        assert!(studio.flip(false));
        assert_eq!(line(&studio).as_deref(), Some("Flipped dropped vertical."));
        studio.throw_away();
        assert_eq!(line(&studio).as_deref(), Some("Threw away dropped."));

        // A selection cleared, and a cut.
        land_named(&mut studio, "fourth");
        lasso(&mut studio, &SQUARE);
        key_down(&mut studio, delete());
        assert_eq!(line(&studio).as_deref(), Some("Cleared what was selected of fourth."));
        lasso(&mut studio, &SQUARE);
        studio.select(SelectKey::Invert);
        assert!(studio.cut());
        assert_eq!(
            line(&studio).as_deref(),
            Some("Cut what was selected of fourth into hand, and committed the rest to the ground.")
        );
        studio.throw_away();
        lasso(&mut studio, &SQUARE);
        key_down(&mut studio, delete());
        assert_eq!(line(&studio).as_deref(), Some("Cleared what was selected of the ground."));

        // Export as PNG's commit on the way (with no home folder it writes
        // nothing, but the commit came first).
        land_named(&mut studio, "fifth");
        assert!(studio.export("20261111-120000".to_owned()).is_none());
        assert_eq!(line(&studio).as_deref(), Some("Committed fifth to the ground."));

        // An Image effect applied, by its name; one cancelled leaves the
        // line as the command's commit set it.
        land_named(&mut studio, "sixth");
        assert_eq!(studio.menu("image.noise"), Then::EffectSheet);
        studio.cancel_effect();
        assert_eq!(line(&studio).as_deref(), Some("Committed sixth to the ground."));
        assert_eq!(studio.menu("image.blur"), Then::EffectSheet);
        assert!(studio.apply_effect());
        assert_eq!(line(&studio).as_deref(), Some("Applied Blur to the ground."));

        // Cut out subject.
        land_named(&mut studio, "seventh");
        let job = studio.cut_out().expect("a job");
        let left_half = |image: &RgbaImage| {
            let width = image.width();
            Ok(GrayImage::from_fn(width, image.height(), |x, _| image::Luma([if x < width / 2 { 255 } else { 0 }])))
        };
        assert!(studio.cut_done(job.run(left_half), studio.hands));
        assert_eq!(line(&studio).as_deref(), Some("Cut out the subject of seventh, and erased the rest."));

        // New starts over with none.
        studio.make_new(SIZE);
        assert_eq!(line(&studio), None);
    }

    /// An ADJUST push names its row and its push once it's baked, into the
    /// picture in hand or the ground; one backed out of with Esc sets
    /// nothing ([237]). Driven through the window's callbacks, the line
    /// on the strip.
    #[test]
    fn a_bake_names_its_push_and_a_back_out_sets_nothing() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.land("varied".to_owned(), varied(300, 200), "varied.png".to_owned());
        let studio = Rc::new(RefCell::new(studio));
        wire_adjust(&app, &studio);
        show(&app, &studio.borrow());
        assert_eq!(app.get_commitment(), "");

        app.set_adjust_hue(12.0);
        app.invoke_adjust_changed();
        assert_eq!(app.get_commitment(), "", "nothing baked while held");
        app.invoke_adjust_released();
        assert_eq!(app.get_commitment(), "Baked Hue +12 into varied.");

        // Esc mid-push: nothing baked, the line as it was.
        app.set_adjust_contrast(-30.0);
        app.invoke_adjust_changed();
        studio.borrow_mut().back_out_adjust();
        app.invoke_adjust_released();
        assert_eq!(app.get_commitment(), "Baked Hue +12 into varied.");

        // The ground.
        studio.borrow_mut().enter();
        app.set_adjust_lightness(-4.0);
        app.invoke_adjust_changed();
        app.invoke_adjust_released();
        assert_eq!(app.get_commitment(), "Baked Lightness -4 into the ground.");

        // A push baked early by a commit names itself, then the commit.
        studio.borrow_mut().land("next".to_owned(), varied(300, 200), "next.png".to_owned());
        app.set_adjust_saturation(20.0);
        app.invoke_adjust_changed();
        studio.borrow_mut().settle_adjust();
        assert_eq!(line(&studio.borrow()).as_deref(), Some("Baked Saturation +20 into next."));
    }

    /// Save names the file it wrote ([237]), after the commit it makes on
    /// the way.
    #[test]
    fn save_names_the_file_on_the_line() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let (_, dir) = scratch("commitment-save");
        let mut studio = Studio::new(None, Remembered::open(None));
        studio.canvas.piece.save(Some(&dir.join("piece.zyme"))).expect("saved");
        land_named(&mut studio, "first");
        let studio = Rc::new(RefCell::new(studio));
        save_piece(&app, &studio, |_| {});
        assert!(!studio.borrow().in_hand(), "committed on the way");
        assert_eq!(app.get_commitment(), "Saved piece.zyme.");
        assert_eq!(line(&studio.borrow()).as_deref(), Some("Saved piece.zyme."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// [265]: every tool on the bar has its own page in `docs/promise/`,
    /// named as it is on screen ([470]), Select's one page for every kind.
    #[test]
    fn every_tool_has_its_documentation_entry() {
        for tool in Tool::ALL {
            let entry = tool.docs();
            assert!(entry.starts_with("promise/"), "{entry}");
            assert!(zyme_app::docs::exists(&entry), "{} has no page at {entry}", tool.name());
        }
        for member in select::MEMBERS {
            assert_eq!(Tool::Select(member).docs(), "promise/select", "{member:?}");
        }
    }

    /// [265] in the window: a right-click on a tile offers Show
    /// documentation alone, which asks for that tool's entry and closes;
    /// Esc closes it asking nothing, and no tool is taken up.
    #[test]
    fn a_tools_right_click_shows_its_documentation() {
        use i_slint_backend_testing::ElementHandle;
        use slint::LogicalPosition;
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
        let studio = studio_with_a_layer();
        let asked = Rc::new(RefCell::new(Vec::<String>::new()));
        {
            let asked = Rc::clone(&asked);
            app.on_show_docs(move |entry| asked.borrow_mut().push(entry.to_string()));
        }
        show(&app, &studio);
        let middle = |found: ElementHandle| {
            let (at, size) = (found.absolute_position(), found.size());
            LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
        };
        // A tile, apart from the menu bar's titles of the same name.
        let tile = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .find(|element| element.size().height == 56.0)
                .map(middle)
                .unwrap_or_else(|| panic!("the {label} tile shows"))
        };
        let offered = || {
            ElementHandle::find_by_accessible_label(&app, "Show documentation")
                .find(|element| element.size().width > 0.0)
                .map(middle)
        };
        let press = |position: LogicalPosition, button: PointerEventButton| {
            app.window().dispatch_event(WindowEvent::PointerMoved { position });
            app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
            app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
            slint::platform::update_timers_and_animations();
        };

        assert!(offered().is_none(), "closed at first");
        for (name, entry) in [
            ("Blur", "promise/blur"),
            ("Gwarp", "promise/gwarp"),
            ("Select", "promise/select"),
            ("Shape", "promise/shape"),
        ] {
            press(tile(name), PointerEventButton::Right);
            press(offered().unwrap_or_else(|| panic!("offered on {name}")), PointerEventButton::Left);
            assert_eq!(asked.borrow().last().map(String::as_str), Some(entry), "{name}");
            assert!(offered().is_none(), "choosing closes it");
        }
        press(tile("Dust"), PointerEventButton::Right);
        assert!(offered().is_some());
        app.window().dispatch_event(WindowEvent::KeyPressed { text: char::from(slint::platform::Key::Escape).into() });
        assert!(offered().is_none());
        assert_eq!(asked.borrow().len(), 4);
        assert_eq!(studio.canvas.tool(), Tool::Move, "a right-click picks no tool");
    }

    /// The window stops at its minimum size and nothing is cut off there
    /// (`core/app-feel.md` §3.15): with every tool's options bar, with a
    /// selection showing, with a picture in hand and with the status strip
    /// showing a line.
    #[test]
    fn nothing_is_cut_off_at_the_minimum_size() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut studio = Studio::new(None, Remembered::open(None));
        show(&app, &studio);
        eprintln!("empty: {:?}", zyme_app::testing::minimum_size(&app));
        zyme_app::testing::assert_fits_at_minimum(&app);
        for tool in Tool::ALL {
            if !studio.choose_tool(tool) {
                continue;
            }
            show(&app, &studio);
            eprintln!("{}: {:?}", tool.name(), zyme_app::testing::minimum_size(&app));
            zyme_app::testing::assert_fits_at_minimum(&app);
        }
        // A picture in hand over the ground: ADJUST works on it, and the
        // right side names it.
        land(&mut studio, [90, 90, 90, 255], 200);
        for tool in Tool::ALL {
            if !studio.choose_tool(tool) {
                continue;
            }
            show(&app, &studio);
            eprintln!("in hand, {}: {:?}", tool.name(), zyme_app::testing::minimum_size(&app));
            zyme_app::testing::assert_fits_at_minimum(&app);
        }
        // A selection puts its actions at the end of the bar, after
        // whatever the tool in hand has there.
        for tool in Tool::ALL {
            if !studio.choose_tool(tool) {
                continue;
            }
            show(&app, &studio);
            app.set_has_selection(true);
            eprintln!("selection, {}: {:?}", tool.name(), zyme_app::testing::minimum_size(&app));
            zyme_app::testing::assert_fits_at_minimum(&app);
            app.set_has_selection(false);
        }
        // The strip's line, and its commitment beside it, as long as they get.
        app.set_status(
            "Committed a long-named picture of a sunset over the sea to the ground, and the one before it.".into(),
        );
        app.set_commitment("Committed sunset to the ground.".into());
        eprintln!("status: {:?}", zyme_app::testing::minimum_size(&app));
        zyme_app::testing::assert_fits_at_minimum(&app);
    }

    /// File ▸ Open recent ([484]): a piece Z saved is offered here, its
    /// entry lands it in hand as `zyme-promise PICTURE` would, and Promise's
    /// own save goes to the top of the one list.
    #[test]
    fn open_recent_offers_the_pieces_z_saved() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let (config, dir) = scratch("recent");
        let (io, _) = config.join(SLUG, true);
        let from_z = dir.join("from-z.zyme");
        let mut doc = zyme_format::Document::new(40, 50);
        doc.layers.push(zyme_format::Layer::new("red", RgbaImage::from_pixel(40, 50, image::Rgba([255, 0, 0, 255]))));
        zyme_format::save_as(&from_z, &mut doc).expect("save");
        let mut z = Recent::open(Recent::shared(config.file()));
        z.remember(&from_z).expect("Z saved it");

        let mut studio = Studio::new(Some(io), Remembered::open(None));
        show_recent(&app, &mut studio);
        let labels: Vec<String> = app.get_recent_items().iter().map(|item| item.label.to_string()).collect();
        assert_eq!(labels, ["from-z.zyme", "", "Clear list"]);
        assert_eq!(studio.menu("file.recent.0"), Then::OpenRecent(from_z.clone()));
        assert_eq!(studio.menu("file.recent.4"), Then::ShowRecent, "no such entry");

        land(&mut studio, [0, 0, 255, 255], 20);
        let mine = dir.join("mine.zyme");
        let result = studio.canvas.piece.save(Some(&mine));
        assert!(finish_save(&app, &mut studio, result));
        assert_eq!(z.files(), [mine, from_z], "Z sees Promise's save at the top");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
