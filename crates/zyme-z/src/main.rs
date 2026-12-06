//! Z: the master canvas app (`apps/z.md`). Every tool the canvas has, with no
//! limits attached: Move (with its resize handles), Blur, Noise, Erase,
//! Smudge and Warp, the five blend modes, undo and redo (the canvas's switch,
//! on here: Mod + Z, Mod + Shift + Z), and pictures brought in two ways,
//! at random from its input folder (Import, I, as Promise does) or chosen
//! (Open image…, Mod + O, through Files' picker). The canvas is any size:
//! New asks for it (the last one remembered in Z's own `z.json`), and
//! Canvas size… (Mod + Shift + C) changes it around an anchor (`zyme_canvas::size`).
//! Selections are the canvas's (a whole-canvas greyscale mask with marching
//! ants): Select all, Deselect, Invert and Feather, and Delete, Copy and
//! Cut to a new layer through it, each of those three one undo step, from
//! the Select and Edit menus, the options bar or their Photoshop keys. Marquee (M: rectangle or
//! ellipse) and Lasso (L: freehand, polygon or magnetic) make selections by hand,
//! Shift adding, Mod subtracting, each with its own feather and
//! anti-alias. Quick (Q: a brush whose dabs grow over similar colour to
//! strong edges) and Wand (A: a click selects by colour, joined to it or
//! anywhere) read the current layer, each with its own tolerance.
//! Shape (U, [88]) drags out a mask shape (a primitive, or a `.zb` from the
//! shape library, `~/Zyme/shapes`), moved, scaled and turned with handles,
//! and Enter commits it to the selection (Shift adds, Mod subtracts); its
//! settings save new shapes from the current layer's alpha or brightness,
//! or from the selection, into the library (`zyme_canvas::library`,
//! shared with Promise since [225]).
//! Cut out subject (Mod + Shift + O, and Select ▸) runs `zyme-matte`
//! on the current layer on a thread of its own and leaves its subject as
//! an ordinary selection, to refine and then cut or copy (`subject`).
//! Export as PNG (Mod + Shift + W, and File ▸) writes the whole canvas,
//! flattened, and Export layer as PNG (Mod + Alt + Shift + W, and File ▸)
//! what's selected of the current layer, or the whole layer, trimmed;
//! both with their alpha, straight into the output folder (`export`).
//! A Custom theme's sheet ([482], a piece with guide layers, made from the
//! template Settings opens) is the one exception: Export as PNG leaves its
//! guides out and asks where, offering `~/Themes/<piece name>.png`,
//! where Settings lists it as a theme.
//! Layer masks ([85]): each layer row shows its pixels and, if it has one,
//! its mask (`thumb`); clicking the mask's thumbnail targets it, and then
//! every brush paints the mask (Erase hides, or with Restore, X, shows),
//! clicking the pixels' goes back, and Shift + click on the mask disables
//! or enables it. Layer ▸ Add mask adds one (from the selection, or
//! white), targeted, with the Brush in hand to paint it ([165]), and Layer ▸ Mask (or a right-click on the mask's thumbnail)
//! makes it from the selection, applies, deletes, switches and inverts it,
//! each one undo step. Cut to a new layer makes a masked copy of the whole
//! layer, so a rough cut can be touched up after.
//! Mirror ([89]): Y switches it on and off, Image ▸ Mirror
//! picks its axis through the canvas's centre (vertical, horizontal or
//! both) and Mirror duplicate (Shift + Y) makes flipped twins of the
//! current layer, linked for the session: with Mirror on, a move, a
//! resize, a warp or a stroke on one is mirrored onto the others, one
//! undo step. A faint guide shows the axis, and a linked layer's row says
//! so (`zyme_canvas::mirror`).
//! Move turns, distorts and flips ([90], `zyme_canvas::transform`): a
//! drag just outside a corner turns the layer about its centre (Shift
//! snaps to 15°), Mod + drag on a corner moves that corner alone (Mod +
//! Shift skews), and H and Shift + H (and Layer ▸ Flip)
//! flip it, each one undo step.
//! Layers reorder ([101]): a layer row dragged up or down the list lands
//! where a line shows it will (Esc cancels), and Photoshop's Mod + ] and
//! Mod + [ move the current layer up and down the stack, with Shift to the
//! top and the bottom. The layer keeps its mask and stays the current
//! layer; each move is one undo step (`zyme_canvas::Piece::move_layer`).
//! Several layers ([102]): Mod + click on a row adds the layer to the
//! selection (or takes it out), Shift + click selects the range from the
//! current layer, and a plain click selects one. Move, its handles, turns,
//! distorts and flips work on every selected layer about their joint
//! bounds; the eyes, Duplicate (Mod + J with nothing selected), Delete,
//! the opacity slider and the blend modes act on every selected layer, and
//! a selected row dragged takes the others along; each is one undo step.
//! Painting, masks and selections stay on the current layer.
//! Copy and paste ([189]): Mod + C copies the selected layers whole (or,
//! with a selection, what it selects of the current layer), Mod + X copies
//! and then deletes them (or clears the selection's pixels), and Mod + V
//! pastes as new layers above the current one, in place and selected, one
//! undo step each (`Canvas::copy`, `Canvas::paste`). The clipboard is the
//! studio's own, for this window only.
//! Pictures copied in Files or on the desktop paste too ([250]): the file
//! clipboard every Zyme process shares (`zyme_filing::clipboard`), read
//! when Paste is asked for. Its pictures land as dropped ones do, new
//! layers fitted and centred where the canvas was right-clicked, or at
//! the view's centre for Mod + V and Edit ▸ Paste. Paste takes whichever
//! was copied last: Z's copy keeps its time, and the file clipboard's is
//! its file's (`Clipboard::written`). The files are only read, so a cut
//! in Files stays there to move.
//! Merge ([103]): Mod + E merges the current layer down (or, with several
//! selected, merges them), Mod + Shift + E merges the visible layers, and
//! the Layer menu (and a layer row's right-click) has those and Flatten image; masks are
//! applied and each layer goes in through its blend and opacity
//! (`zyme_canvas::Piece::merge`), one undo step each.
//! The tool bar ([105]): the settings panel's TOOLBAR list shows every
//! tool with an eye to hide it from the bar (its key still works) and a
//! drag to reorder it, and Reset puts back the default; the arrangement is
//! kept by name in `z.json` (`toolbar`). The selection tools are the kinds
//! of one Select tool there and on the bar ([166], `select`), on Q: a click
//! or Q takes it up at the kind last used (kept in `z.json`), Q again the
//! next kind, and the options bar opens with a dropdown (`@zyme`'s flyout)
//! of them all, then the four combine modes.
//! Drops ([116]): pictures dragged from Files, the desktop or another
//! program onto the canvas land as new layers above the current one, the
//! first centred on the drop point and the rest cascading from it, read as
//! Import reads them (a `.zyme` as its flattened picture), selected with
//! the last current, one undo step (`zyme_canvas::Piece::drop_layers`).
//! Drag out ([117]): a layer row dragged out of Z, or with Move a Mod +
//! drag inside the selection, lands on Files or the desktop as the PNG
//! Export as PNG writes, `<layer name>.png`, a temporary file offered as a
//! file path; a row let go on the list still reorders (`zyme_canvas::drag`).
//! Menus ([121], `menus`): Photoshop's layout under the visibility tiers
//! (`core/app-feel.md` §3.7): a menu bar (File, Edit, Image, Layer, Select)
//! with every command and its key, F10 opening it; an options bar with the
//! tool's settings in one row and, while something is selected, its
//! actions; LAYERS alone on the right; and right-click menus on the
//! canvas, the layer rows and the mask thumbnails. Every item goes by its
//! id through `Studio::menu`, a key's `Action` where it has one.
//! Adjust ([122], [131]): the top of the right panel, always there, holds
//! the current layer's hue, saturation, lightness, brightness and
//! contrast as five sliders, live as they drag and one undo step when let
//! go; a double-click on one puts it back to 0, Reset all all five.
//! Layer ▸ Hue/Saturation (Mod + U) focuses the section. It's a property
//! of the layer, as opacity is, saved in `.zyme` and applied when it's
//! drawn (`zyme_format::Adjust`); an adjusted layer has an `adj` badge on
//! its row, whose double-click makes it current and focuses the section.
//! Adjustment layers ([140], `effects`, on [133]'s engine): Layer ▸ New
//! adjustment layer ▸ Blur, Noise or Hue/Saturation/Lightness adds one
//! above the current layer, current and empty, with Noise in hand to
//! paint it in (Erase takes it out); while it's current the section shows
//! its settings instead of the five, live and one undo step let go, the
//! options bar says what the brush does to it, and the opacity reads
//! Amount. Its row has its kind's glyph and its mask. Any row is renamed
//! by a double-click or Layer ▸ Rename layer…, one undo step.
//! Deeper ([469], Image ▸ Deeper, `deeper`): a frame in the canvas's own
//! proportions laid over it, moved and scaled by its corners, upright and
//! never under a quarter of the canvas; Enter flattens the document, crops
//! it to the frame and brings the crop back to the canvas's size through
//! the Upscaler's Real-ESRGAN on a thread of its own, the status line
//! saying so and Esc cancelling, and the result replaces the document as
//! one layer, one undo step. Without the model or its runtime the crop is
//! enlarged plainly and the status line says why.
//! Save and Save As write `.zyme` with each layer's lineage, at the piece's
//! size. Its folders are its own entry in the central `io.json` (`z`).
//!
//! The canvas is `zyme-canvas` (`Canvas<Kind>`, no budget): the camera, the
//! layers and their flatten, the brushes, warp, resizing, the keys and the
//! gestures; on screen it's `@zyme/canvas.slint`, filled by
//! `canvas_glue!`, both shared with Promise so the feel can't drift. Z adds
//! its window (`ui/app.slint`), its letters (`tools`) and its key table
//! (`keys`). `ZYME_PERF=1` writes a row of timings per frame, and
//! `zyme-z --bench` plays scripted gestures and prints their frame times
//! (`perf`, `core/performance.md`).

mod deeper;
mod effects;
mod keys;
mod menus;
mod perf;
mod thumb;
mod toolbar;
mod tools;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use futures_channel::oneshot;
use image::RgbaImage;
use slint::{Color, ComponentHandle, DataTransfer, Model, ModelRc, SharedString, VecModel};
use zyme_canvas::keys::CanvasKey;
use zyme_canvas::keys::MOD;
use zyme_canvas::piece::{self, Anchor};
use zyme_canvas::{drag, export};
use zyme_filing::clipboard::Clipboard;
// Select's kinds ([166]), shared with Promise ([208]).
use zyme_canvas::select::{self, Member};
// The size sheet's presets, limits and remembered size, shared with
// Promise ([223]).
use zyme_canvas::size::{self, Remembered};
// The Brushes menu's list and each tool's tip ([185]), shared with Promise.
use zyme_canvas::tips as brushes;
// The Shape tool's picker ([88]), shared with Promise ([225]).
use zyme_canvas::library as shapes;
use zyme_canvas::{
    Arrange, Axis, Canvas, Cap, Combine, Finish, Flip, Greys, Kind, MaskOp, Merge, Pressed, SelectKey, Shape, Trace,
};
use zyme_format::{Adjust, Blend};
use zyme_io::recent::Recent;
use zyme_io::{AppIo, Config, Draw, Drawn, settings};
// Cut out subject ([87]), shared with Promise ([208]).
use zyme_matte::subject;

use keys::{Action, Context};
use toolbar::{Slot, Toolbar};

slint::include_modules!();

// The canvas on screen: `redraw`, the `show_*`, `ask_frame`, `key_press`
// and `wire_canvas`, shared with Promise.
zyme_canvas::canvas_glue!(App, Studio);
zyme_canvas::studio_glue!(App, Studio, "Z", SLUG);
zyme_canvas::brush_glue!(App);

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// The selection tools' modes, in the panel's order: New, Add, Subtract,
/// Intersect ([96]).
const COMBINES: [Combine; 4] = [Combine::Replace, Combine::Add, Combine::Subtract, Combine::Intersect];

/// Z's name in the central input/output config.
const SLUG: &str = "z";

/// What Open image… offers: what the canvas reads (`piece::read`), a
/// `.zyme` piece flattened, or opened whole onto an empty canvas
/// (`Studio::opens_whole`, [133]).
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// How often a change to the config made elsewhere is looked for: the
/// tick Files follows it on.
const TICK: Duration = Duration::from_secs(1);

/// Export as PNG's name for a piece not yet saved, as the save dialog
/// offers `untitled.zyme`.
const UNTITLED: &str = "untitled";

struct Studio {
    /// The piece, the camera, the tool in hand and the gesture. No budget,
    /// and undo on.
    canvas: Canvas<Kind>,
    /// Its entry in `io.json`: where Import draws from and where Save opens.
    /// `None` without a home folder.
    io: Option<AppIo>,
    draw: Draw,
    /// A picture is being chosen or read: one at a time.
    importing: bool,
    /// The save dialog is open.
    asking_where: bool,
    /// Export as PNG or Export layer as PNG is writing: one at a time.
    exporting: bool,
    /// What a press offers to drag out of Z as PNGs ([117]).
    outbox: drag::Outbox,
    /// Cut out subject: the newest request's number while it's out (an
    /// older one landing is dropped), and how many have been made.
    cutting: Option<u64>,
    requests: u64,
    /// A cut-out that came back during a press: the canvas's size it was
    /// made for and its mask, selected at the release.
    landed: Option<((u32, u32), image::GrayImage)>,
    /// Deeper ([469]): its request's number while it works (cancelled, or
    /// an older one landing, is dropped), an answer that came back during
    /// a press, laid at the release, and what opens the model (a stand-in
    /// in the tests).
    deepening: Option<u64>,
    deepened: Option<deeper::Done>,
    upscaler: deeper::Opener,
    /// New was pressed once on an unsaved piece.
    confirm_new: bool,
    /// The size New offers: the last one it made.
    sizes: Remembered,
    /// File ▸ Open recent's pieces, shared with Promise ([484]).
    recent: Recent,
    /// The tool bar's order and its hidden tools ([105]).
    toolbar: Toolbar,
    /// The tool the mask Brush was taken up from ([153]), given back when
    /// no mask is targeted any more, since the Brush paints only a mask.
    brush_from: Kind,
    /// The Shape tool's picker: the primitives and the shape library.
    shapes: shapes::Library,
    /// The brushes that reveal: each one's tip and spacing, and the
    /// Brushes menu's list ([185]).
    brushes: brushes::Brushes,
    /// Shape from layer brightness: the threshold and the softness, in
    /// levels (0–255).
    threshold: f32,
    softness: f32,
    /// What Copy or Cut took ([189]), bottom first, for Paste: Z's own
    /// clipboard, for this window only.
    clipboard: Vec<zyme_format::Layer>,
    /// When Copy or Cut last filled `clipboard`, to tell it from a newer
    /// copy in Files ([250]).
    copied_at: Option<SystemTime>,
    /// The file clipboard every Zyme process shares ([250]); in tests one
    /// that is always empty unless a test points it at a scratch folder.
    files: Clipboard,
    /// It held pictures when last read (`paste_check`): Paste is on.
    files_pastable: bool,
    /// Where the canvas was last right-clicked, in the view: where its
    /// menu's Paste lands a picture.
    menu_point: (f32, f32),
    status: String,
}

/// What a key's action leaves for the window to do.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// The studio changed: show it.
    Show,
    Import,
    Open,
    /// Save, or Save As (`true`).
    Save(bool),
    /// Export as PNG (the canvas) or Export layer as PNG (`true`).
    Export(bool),
    CutOut,
    /// Deeper's frame committed: its work to start ([469]).
    Deepen,
    /// Open (`true`) or close the Keys sheet.
    Sheet(bool),
    /// Open the size sheet for Canvas size (`true`), or close it.
    SizeSheet(bool),
    /// New's size sheet: New chosen on a saved piece, or twice.
    New,
    /// Open (`true`) or close the feather sheet.
    FeatherSheet(bool),
    /// Focus the Adjust section ([131]).
    FocusAdjust,
    /// The name of the row `usize` from the top, to type over ([140]).
    Rename(usize),
    /// Pictures copied in Files to read and land at the canvas point
    /// ([250]), as dropped ones do.
    Paste(Vec<PathBuf>, (i32, i32)),
    /// The settings panel opened, or closed.
    Settings,
    CloseSettings,
    /// The menu bar opened from the keyboard.
    MenuBar,
    /// A layer row's or a tool row's drag cancelled: it lands nowhere.
    CancelDrag,
    /// File ▸ Open recent's piece to open, as Open image… would ([484]).
    OpenRecent(PathBuf),
    /// Open recent's list changed (Clear list, or a piece gone): shown again.
    ShowRecent,
    Nothing,
}

/// What a press in the view started.
enum Down {
    /// The canvas's own: a pan, a resize, the tool's.
    Canvas,
    /// A lift ([117]): its files offered to drag out of Z, and their
    /// drag image.
    Lifted(Vec<PathBuf>, slint::Image),
    /// A lift with nothing to carry.
    Nothing,
}

impl Studio {
    /// A studio on a new piece at the size New last made (`sizes`).
    fn new(io: Option<AppIo>, sizes: Remembered) -> Studio {
        let mut canvas = Canvas::new(&tools::ALL, zyme_canvas::Unlimited, sizes.size()).with_undo(Cap::DEFAULT);
        // A new piece is Paper over a transparent canvas ([485]); the view
        // shows the checkerboard wherever every layer is clear.
        let (width, height) = sizes.size();
        canvas.start(zyme_format::Document::on_paper(width, height));
        // Move turns and distorts the layer too ([90]).
        canvas.transforms = true;
        // Blur, Noise and HSV adjustment layers ([133]), and a `.zyme`
        // opened onto an empty canvas keeps them live.
        canvas.adjustments = true;
        // The shape library is `shapes` in `~/Zyme`, beside the folders
        // `io.json` names; without a home there are only the primitives.
        let shapes = shapes::Library::open(io.as_ref().map(|io| io.config().home().join(shapes::FOLDER)));
        if let Some(stencil) = shapes.stencil() {
            canvas.choose_stencil(stencil);
        }
        // File ▸ Open recent's list, shared with Promise in recent.json
        // beside io.json ([484]).
        let recent = Recent::open(io.as_ref().and_then(|io| Recent::shared(io.config().file())));
        Studio {
            canvas,
            shapes,
            recent,
            brushes: brushes::Brushes::open(None, &brushes::TOOLS),
            threshold: 128.0,
            softness: 32.0,
            io,
            draw: Draw::new(),
            importing: false,
            asking_where: false,
            exporting: false,
            outbox: drag::Outbox::new(SLUG),
            cutting: None,
            requests: 0,
            landed: None,
            deepening: None,
            deepened: None,
            upscaler: zyme_upscaler::Upscaler::open,
            confirm_new: false,
            sizes,
            toolbar: Toolbar::open(None),
            brush_from: Kind::Erase,
            clipboard: Vec::new(),
            copied_at: None,
            files: if cfg!(test) { Clipboard::nowhere() } else { Clipboard::user() },
            files_pastable: false,
            menu_point: (0.0, 0.0),
            status: String::new(),
        }
    }

    /// A press in the view at the screen point (`x`, `y`): a lift out of
    /// Z (`lifts_at`), a pan, a brush resize, or the tool's
    /// (`Canvas::pointer_down`).
    fn pointer_down(&mut self, x: f32, y: f32, control: bool) -> Down {
        if self.lifts_at(x, y, control) {
            return self.lift();
        }
        let adjusted = !self.adjust().is_none();
        if let Some(pressed) = self.canvas.pointer_down(x, y, control) {
            self.pressed(pressed, adjusted);
        }
        Down::Canvas
    }

    /// A press at the screen point (`x`, `y`) lifts what's selected out of
    /// Z ([117]): Mod held, Move in hand, and the point inside the
    /// selection (at least half selected, inside its ants). On one of the
    /// layer's corners Mod still distorts, and everywhere else, Space
    /// held, or with no selection it still pans (`core/app-feel.md` §3.1).
    fn lifts_at(&self, x: f32, y: f32, control: bool) -> bool {
        let canvas = &self.canvas;
        if !(control || canvas.hand.control()) || canvas.hand.space() || canvas.tool() != Kind::Move {
            return false;
        }
        let Some(selection) = canvas.selection() else { return false };
        let (x, y) = canvas.camera.to_canvas(x, y);
        !canvas.distorts_at(x, y) && selection.at(x.floor() as i32, y.floor() as i32) >= 128
    }

    /// The lift's part: what's selected of the current layer, cut as Export
    /// as PNG cuts it (`Canvas::part`), offered as `<layer name>.png`, with
    /// its thumbnail to drag. Nothing showing in the selection says so and
    /// lifts nothing; the press does nothing else either way.
    fn lift(&mut self) -> Down {
        self.confirm_new = false;
        let (Some(layer), Some(pixels)) = (self.canvas.piece.layer(), self.canvas.part()) else {
            self.status = "Nothing of this layer shows in the selection: nothing to drag.".to_owned();
            return Down::Nothing;
        };
        let name = export::stem(&layer.props.name);
        let image = thumb::pixels(&pixels, Adjust::default());
        let paths = self.outbox.offer(vec![drag::Part { name, pixels: drag::Pixels::Cut(pixels) }]);
        if paths.is_empty() {
            self.status = "Couldn't make a file to drag.".to_owned();
            return Down::Nothing;
        }
        self.status = String::new();
        Down::Lifted(paths, image)
    }

    /// Layer row `row` pressed (top first): what its drag carries out of Z
    /// ([117]), offered as files. A selected row carries every selected
    /// layer, top first, each its own `<layer name>.png`, as a selected
    /// row dragged in the list takes the others along ([102]); any other
    /// row its own layer. Each whole, cut as Export as PNG cuts a layer
    /// with nothing selected, on the writer's thread; adjustment layers
    /// carry nothing. Empty with no such row.
    fn offer_row(&mut self, row: usize) -> Vec<PathBuf> {
        let piece = &self.canvas.piece;
        let Some(index) = piece.doc.layers.len().checked_sub(row + 1) else { return Vec::new() };
        let indexes = if piece.is_selected(index) { piece.selected() } else { vec![index] };
        let parts = indexes
            .into_iter()
            .rev()
            .filter_map(|index| piece.doc.layers.get(index))
            // An adjustment layer has no pixels to carry ([140]).
            .filter(|layer| !layer.is_adjustment())
            .map(|layer| drag::Part {
                name: export::stem(&layer.props.name),
                pixels: drag::Pixels::Whole(Box::new(layer.clone())),
            })
            .collect();
        self.outbox.offer(parts)
    }

    /// A drag out of the view or the layer list started: it waits for its
    /// files, and one that can't be written says so.
    fn drag_began(&mut self) {
        if let Err(e) = self.outbox.began() {
            self.status = format!("Couldn't make the PNG to drag: {e}");
        }
    }

    /// A press at (`x`, `y`) in canvas pixels, for the tool in hand, as
    /// `Canvas::press` takes it; `pointer_down` is the one for screen points.
    #[cfg(test)]
    fn press(&mut self, x: f32, y: f32) -> Pressed {
        let adjusted = !self.adjust().is_none();
        let pressed = self.canvas.press(x, y);
        self.pressed(pressed, adjusted);
        pressed
    }

    /// A press reached the tool: it says why nothing started, or that a
    /// stroke on an `adjusted` layer put its adjustment into the pixels
    /// first ([172]). Nothing is ever spent here.
    fn pressed(&mut self, pressed: Pressed, adjusted: bool) {
        self.confirm_new = false;
        self.status = match pressed {
            Pressed::NoLayer => "Import or open a picture first.".to_owned(),
            Pressed::Started if adjusted && self.adjust().is_none() => "Adjustment applied.".to_owned(),
            Pressed::Started | Pressed::Missed | Pressed::Spent => String::new(),
        };
    }

    /// Takes `tool` in hand, unless a gesture is under way. The Brush only
    /// while a mask is targeted ([153]).
    fn choose_tool(&mut self, tool: Kind) -> bool {
        if tool == Kind::Brush && !self.canvas.piece.on_mask() {
            self.status = "The Brush paints a mask: click a mask's thumbnail first.".to_owned();
            return false;
        }
        let from = self.canvas.tool();
        let chosen = self.canvas.choose_tool(tool);
        if chosen && tool == Kind::Brush && from != Kind::Brush {
            self.brush_from = from;
        }
        if chosen {
            self.status = String::new();
            // Shapes saved elsewhere since show up when Shape is taken.
            if tool == Kind::Shape {
                self.reload_shapes();
            }
            self.note_member();
        }
        chosen
    }

    /// Takes the mask Brush up with `fore` to paint (0 hides, 255 shows),
    /// as a new adjustment layer does: the way an app puts it in hand with
    /// a chosen foreground ([153], `Canvas::take_brush`).
    fn hold_brush(&mut self, fore: u8) -> bool {
        let from = self.canvas.tool();
        let taken = self.canvas.take_brush(fore);
        if taken && from != Kind::Brush {
            self.brush_from = from;
        }
        taken
    }

    /// With no mask targeted the Brush has nothing to paint, and it's off
    /// the bar: the tool it was taken up from comes back ([153]). Every
    /// `show` starts here, so whatever untargeted the mask (the pixels'
    /// thumbnail, another layer, the mask deleted, an undo) is covered.
    fn settle_brush(&mut self) {
        if self.canvas.tool() == Kind::Brush && !self.canvas.piece.on_mask() {
            self.canvas.choose_tool(self.brush_from);
        }
    }

    /// The selection tool in hand, as Select's kind ([166]); `None` for a
    /// tool outside it.
    fn member(&self) -> Option<Member> {
        Member::of(self.canvas.tool(), self.canvas.marquee.shape, self.canvas.lasso.trace)
    }

    /// A selection tool in hand becomes Select's kind last used, kept in
    /// `z.json` for the next launch.
    fn note_member(&mut self) {
        let Some(member) = self.member() else { return };
        if let Err(e) = self.toolbar.use_member(member) {
            self.status = format!("Couldn't keep the tool bar: {e}");
        }
    }

    /// Picks Select's kind `member` ([166]): from the Select slot, the
    /// options bar's dropdown, or Q. False if the tool can't be taken now.
    fn pick(&mut self, member: Member) -> bool {
        if !self.choose_tool(member.tool()) {
            return false;
        }
        let mode = match (member.shape(), member.trace()) {
            (Some(shape), _) => Shape::ALL.iter().position(|&each| each == shape),
            (_, Some(trace)) => Trace::ALL.iter().position(|&each| each == trace),
            _ => None,
        };
        if let Some(mode) = mode {
            self.choose_mode(mode);
        }
        true
    }

    /// Q ([166], `select::keyed`): Select at its kind last used, or with
    /// Select in hand the next kind (`back`: the previous).
    fn key_select(&mut self, back: bool) -> bool {
        self.pick(select::keyed(self.member(), self.toolbar.face(), back))
    }

    /// Reads the shape library again, keeping the chosen shape if it's
    /// still there.
    fn reload_shapes(&mut self) {
        self.shapes.reload();
        if let Some(stencil) = self.shapes.stencil() {
            self.canvas.choose_stencil(stencil);
        }
    }

    /// Every tool that takes a tip has the one `brushes` keeps for it, and
    /// that brush's spacing, flow and dynamics ([286]): its preset, or the
    /// session's tweak of it ([398]).
    fn apply_tips(&mut self) {
        for tool in brushes::TOOLS {
            self.canvas.set_tip(tool, self.brushes.tip(tool));
        }
        self.apply_dynamics();
    }

    /// Every tool that takes a tip has its brush's spacing, flow and
    /// dynamics, as the session has them now ([398]).
    fn apply_dynamics(&mut self) {
        for tool in brushes::TOOLS {
            self.brushes.apply(tool, self.canvas.settings_of_mut(tool));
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
    /// in hand, kept in `z.json`. True if it changed anything.
    fn choose_tip(&mut self, index: usize) -> bool {
        let tool = self.canvas.tool();
        match self.brushes.choose(tool, index) {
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
    /// written: not to the brush, not to `z.json`. True if the brush is
    /// now tweaked.
    fn keep_brush(&mut self) -> bool {
        let (tool, settings) = (self.canvas.tool(), self.canvas.settings());
        self.brushes.keep(tool, &settings);
        self.apply_dynamics();
        self.brushes.tweaked(tool)
    }

    /// The brush settings panel's Back to preset ([398]): the tool in
    /// hand's brush loses the session's tweak, and every tool with it
    /// has its preset again. True if there was one.
    fn brush_to_preset(&mut self) -> bool {
        let reset = self.brushes.reset(self.canvas.tool());
        if reset {
            self.apply_dynamics();
        }
        reset
    }

    /// The picker's shape `index` is the one the Shape tool drags out (and
    /// a placed shape takes it). True if there's one there.
    fn choose_shape(&mut self, index: usize) -> bool {
        // Deeper's frame is its own rectangle ([469]).
        if self.canvas.framed() {
            return false;
        }
        let Some(stencil) = self.shapes.choose(index) else { return false };
        self.canvas.choose_stencil(stencil);
        true
    }

    /// Shape from layer alpha, from layer brightness or from selection:
    /// a new `.zb` in the shape library, named after the layer (or
    /// "selection"), chosen in the picker. Not during a press. What went
    /// wrong, or where it went, on the status line; true if it was saved.
    fn shape_from(&mut self, source: shapes::Source) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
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
                let Some(layer) = self.canvas.piece.layer() else {
                    self.status = "Import or open a picture first.".to_owned();
                    return false;
                };
                let pixels = layer.masked();
                let name = layer.props.name.as_str();
                if source == shapes::Source::Alpha {
                    (zyme_canvas::shapes::from_alpha(&pixels), name.to_owned(), format!("{name}: alpha"))
                } else {
                    let (threshold, softness) = (self.threshold.round(), self.softness.round());
                    let mask = zyme_canvas::shapes::from_brightness(&pixels, threshold, softness);
                    (mask, name.to_owned(), format!("{name}: brightness {threshold} ± {softness}"))
                }
            }
        };
        let (mask, name, derived_from) = made;
        let Some(mask) = mask else {
            self.status = match source {
                shapes::Source::Alpha => "Nothing of this layer shows: no shape made.",
                shapes::Source::Brightness => "Nothing of this layer is that bright: no shape made.",
                shapes::Source::Selection => "Nothing is selected.",
            }
            .to_owned();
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

    /// What the key dispatcher needs to know of the studio.
    fn context(&self, sheet: bool, size_sheet: bool, settings: bool) -> Context {
        Context {
            sheet,
            size_sheet,
            // The window's to say, as `dragging` is.
            feather_sheet: false,
            settings,
            brush: self.canvas.tool().sized(),
            pressing: self.canvas.abandonable(),
            tracing: self.canvas.tracing(),
            anchoring: self.canvas.anchoring(),
            selected: self.canvas.selection().is_some(),
            on_mask: self.canvas.piece.on_mask(),
            masked: self.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some()),
            placed: self.canvas.placed(),
            // The window's to say: the drag is the list's (`ui/app.slint`).
            dragging: false,
            framing: self.canvas.framed() && !self.canvas.pressing(),
            deepening: self.deepening.is_some(),
        }
    }

    /// The selection tool in hand switches to its mode `index` (Marquee's
    /// shape, Lasso's way, `Shape::ALL` and `Trace::ALL`), as a kind picked
    /// from Select's dropdown does; an outline left open in the old one is
    /// dropped. True if it changed.
    fn choose_mode(&mut self, index: usize) -> bool {
        let changed = match self.canvas.tool() {
            Kind::Marquee => Shape::ALL.get(index).is_some_and(|&shape| {
                let changed = shape != self.canvas.marquee.shape;
                self.canvas.marquee.shape = shape;
                changed
            }),
            Kind::Lasso => Trace::ALL.get(index).is_some_and(|&trace| {
                let changed = trace != self.canvas.lasso.trace;
                self.canvas.lasso.trace = trace;
                changed
            }),
            _ => false,
        };
        if changed {
            self.canvas.drop_outline();
            self.note_member();
        }
        changed
    }

    /// The selection tool in hand's feather and anti-alias.
    fn finish(&mut self) -> Option<&mut Finish> {
        match self.canvas.tool() {
            Kind::Marquee => Some(&mut self.canvas.marquee.finish),
            Kind::Lasso => Some(&mut self.canvas.lasso.finish),
            Kind::Quick => Some(&mut self.canvas.quick.finish),
            Kind::Wand => Some(&mut self.canvas.wand.finish),
            _ => None,
        }
    }

    /// The region tool in hand's tolerance (0–255); none for any other.
    fn tolerance(&mut self) -> Option<&mut u8> {
        match self.canvas.tool() {
            Kind::Quick => Some(&mut self.canvas.quick.tolerance),
            Kind::Wand => Some(&mut self.canvas.wand.tolerance),
            _ => None,
        }
    }

    /// Does what a key asks, as far as the studio can, and says what's left
    /// for the window.
    fn key(&mut self, action: Action) -> Then {
        match action {
            Action::Swallow => Then::Nothing,
            Action::OpenSheet => Then::Sheet(true),
            Action::CloseSheet => Then::Sheet(false),
            Action::CloseSizeSheet => Then::SizeSheet(false),
            Action::CloseFeatherSheet => Then::FeatherSheet(false),
            Action::Adjust => self.focus_adjust(),
            Action::CloseSettings => Then::CloseSettings,
            Action::MenuBar => Then::MenuBar,
            Action::CancelDrag => Then::CancelDrag,
            Action::Canvas(CanvasKey::Arrange(arrange)) => {
                self.arrange(arrange);
                Then::Show
            }
            Action::Canvas(CanvasKey::Merge(merge)) => {
                self.merge(merge);
                Then::Show
            }
            // Mod + J with nothing selected duplicates the layers ([102]).
            Action::Canvas(CanvasKey::Select(SelectKey::Copy)) if self.canvas.selection().is_none() => {
                self.duplicate_layers();
                Then::Show
            }
            // Shift + F6 and Select ▸ Feather… ask for the radius first, as
            // Photoshop's do.
            Action::Canvas(CanvasKey::Select(SelectKey::Feather)) if self.canvas.selection().is_some() => {
                if self.canvas.pressing() { Then::Nothing } else { Then::FeatherSheet(true) }
            }
            Action::Canvas(CanvasKey::Select(key)) => {
                self.select(key);
                Then::Show
            }
            Action::Canvas(key) => {
                if self.canvas.key(key) {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::Select { back } => {
                if self.key_select(back) {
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
            Action::Import => Then::Import,
            Action::Open => Then::Open,
            // A warp or a resize being dragged has its preview standing in
            // the layer, and a save reads the layer: it waits for the release.
            Action::Save | Action::SaveAs if self.canvas.previewing() => Then::Nothing,
            Action::Save => Then::Save(false),
            Action::SaveAs => Then::Save(true),
            // As a save waits, so does Canvas size: a drag lands first.
            Action::CanvasSize if self.canvas.pressing() => Then::Nothing,
            Action::CanvasSize => Then::SizeSheet(true),
            // Export reads the piece as a save does, and a drag lands first.
            Action::Export | Action::ExportLayer if self.canvas.pressing() => Then::Nothing,
            Action::Export => Then::Export(false),
            Action::ExportLayer => Then::Export(true),
            // Cut out subject copies the layer as Export reads it.
            Action::CutOut if self.canvas.pressing() => Then::Nothing,
            Action::CutOut => Then::CutOut,
            Action::DeleteLayers => {
                if self.delete_layers() {
                    Then::Show
                } else {
                    Then::Nothing
                }
            }
            Action::SwapGreys => {
                self.canvas.greys = self.canvas.greys.swapped();
                Then::Show
            }
            Action::ResetGreys => {
                self.canvas.greys = Greys::DEFAULT;
                Then::Show
            }
            Action::InvertMask => {
                self.mask_op(MaskOp::Invert);
                Then::Show
            }
            Action::ViewMask => {
                self.view_mask();
                Then::Show
            }
            Action::AddMask { hides } => {
                let done = self.mask_op(if hides { MaskOp::AddHidden } else { MaskOp::Add });
                if done { Then::Show } else { Then::Nothing }
            }
            Action::Clip => {
                toggle_clip(self);
                Then::Show
            }
            Action::Mirror => {
                self.toggle_mirror();
                Then::Show
            }
            Action::MirrorDuplicate => {
                self.mirror_duplicate();
                Then::Show
            }
            Action::Flip { across } => {
                self.flip(across);
                Then::Show
            }
            Action::Copy => {
                self.copy(false);
                Then::Show
            }
            Action::Cut => {
                self.copy(true);
                Then::Show
            }
            Action::Paste => self.paste_at(None),
            Action::Deeper if self.canvas.framed() => Then::Deepen,
            Action::Deeper => {
                self.deeper();
                Then::Show
            }
            Action::DeeperCommit => Then::Deepen,
            Action::DeeperCancel => {
                self.deeper_cancel();
                Then::Show
            }
        }
    }

    /// A menu item, by its id in `ui/app.slint` (`menus::item`): what its
    /// key does if it has one, or Z's own. `Then::Show` when the studio
    /// changed, or what's left for the window; one that can't act says why
    /// on the status line, and the window shows that whatever comes back.
    fn menu(&mut self, id: &str) -> Then {
        use menus::Item;
        let Some(item) = menus::item(id) else { return Then::Nothing };
        let done = match item {
            Item::Key(action) => return self.key(action),
            Item::New => return if self.new_piece() { Then::New } else { Then::Nothing },
            Item::Settings => return Then::Settings,
            Item::Axis(index) => self.choose_axis(index),
            Item::SelectionMask => self.add_mask(),
            Item::Mask(op) => self.mask_op(op),
            Item::LoadMask => self.mask_to_selection(),
            Item::Duplicate => self.duplicate_layers(),
            Item::AllLayers => self.select_all_layers(),
            Item::NewAdjustment(fresh) => self.new_adjustment(fresh),
            Item::Rename => return self.rename_current(),
            Item::PasteHere => return self.paste_at(Some(self.menu_point)),
            Item::Rasterise => self.rasterise(),
            Item::Recent(index) => return self.open_recent(index),
            Item::ClearRecent => {
                if let Err(e) = self.recent.clear() {
                    self.status = format!("Couldn't clear Open recent: {e}");
                }
                return Then::ShowRecent;
            }
        };
        if done { Then::Show } else { Then::Nothing }
    }

    /// File ▸ Open recent's entry `index` ([484]): the piece opened as
    /// Open image… opens it (whole onto an empty canvas, else a layer).
    /// One that has gone since the menu opened says so, and drops out.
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

    /// Select ▸ All layers ([102]): every layer selected, the top one
    /// current. Not during a stroke. True if the selection changed.
    fn select_all_layers(&mut self) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        if count == 0 || self.canvas.stroking() {
            return false;
        }
        let before = self.canvas.piece.selected();
        self.canvas.piece.choose(count - 1);
        self.canvas.piece.pick_range(0);
        self.canvas.piece.selected() != before
    }

    /// Layer ▸ Hue/Saturation (Mod + U): the Adjust section focused
    /// ([131]), for the current layer. Not during a press; with no layer,
    /// says so.
    fn focus_adjust(&mut self) -> Then {
        if self.canvas.pressing() {
            return Then::Nothing;
        }
        self.confirm_new = false;
        if self.canvas.piece.layer().is_none() {
            self.status = "Import or open a picture first.".to_owned();
            return Then::Nothing;
        }
        Then::FocusAdjust
    }

    /// Layer ▸ New adjustment layer ▸ `fresh` ([140], [155]): an
    /// adjustment layer above the current one, current, over the whole
    /// canvas (or the selection, which it then drops), the tool in hand
    /// unchanged. Alt + click is Hide all: its mask black, and the Brush in
    /// hand with white, so the next stroke paints it in. One undo step. Not
    /// during a press.
    fn new_adjustment(&mut self, fresh: effects::Fresh) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        // Each Noise layer its own grain, so two stacked don't double one.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos() ^ since.as_secs() as u32);
        let effect = fresh.effect(seed);
        let (hides, selected) = (self.canvas.alt.held(), self.canvas.selection().is_some());
        if !self.canvas.add_adjustment(effect, hides) {
            return false;
        }
        let name = effects::title(effect);
        self.status = if hides {
            // Hidden, so the Brush in hand with white paints it in ([153]).
            self.hold_brush(255);
            format!("{name} layer added, hidden: the Brush's white paints it in, X swaps to black.")
        } else if selected {
            format!("{name} layer added inside the selection.")
        } else {
            format!("{name} layer added over the whole canvas · {MOD}+I hides it all, to paint it in.")
        };
        true
    }

    /// The current adjustment layer's settings, as the section shows them
    /// (`effects::values`), or `None` on a layer of pixels.
    fn effect_values(&self) -> Option<[f32; 3]> {
        self.canvas.effect().map(effects::values)
    }

    /// The section's settings moved on an adjustment layer ([140]): its
    /// effect through them, live, no undo step until it's let go
    /// (`settle_adjust`). True if anything changed.
    fn preview_effect(&mut self, values: [f32; 3]) -> bool {
        let Some(effect) = self.canvas.effect() else { return false };
        self.canvas.adjust_effect(effects::with_values(effect, values))
    }

    /// Layer ▸ Rename layer…: the current layer's row, to type its name
    /// over. With no layer, says so.
    fn rename_current(&mut self) -> Then {
        let piece = &self.canvas.piece;
        let Some(index) = piece.current() else {
            self.status = "Import or open a picture first.".to_owned();
            return Then::Nothing;
        };
        Then::Rename(piece.doc.layers.len() - 1 - index)
    }

    /// The row `row` from the top renamed `name` ([140]): one undo step.
    /// An empty name keeps the old one. Not during a stroke.
    fn rename_row(&mut self, row: usize, name: &str) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        !self.canvas.stroking() && self.canvas.piece.rename_layer(index, name)
    }

    /// The current layer's adjustment, for the Adjust section to show.
    fn adjust(&self) -> Adjust {
        self.canvas.piece.layer().map(|layer| layer.props.adjust).unwrap_or_default()
    }

    /// The Adjust section's values moved: the current layer through them,
    /// live, no undo step yet. True if anything changed.
    fn preview_adjust(&mut self, adjust: Adjust) -> bool {
        !self.canvas.pressing() && self.canvas.piece.adjust_layer(adjust)
    }

    /// An Adjust slider let go (or reset): what it changed is one undo
    /// step.
    fn settle_adjust(&mut self) {
        self.canvas.piece.settle_props();
    }

    /// A double-click on the `adj` badge of the row `row` from the top:
    /// that layer current, and the Adjust section focused.
    fn adjust_badge(&mut self, row: usize) -> Then {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return Then::Nothing };
        if self.canvas.stroking() {
            return Then::Nothing;
        }
        if self.canvas.piece.current() != Some(index) {
            self.canvas.piece.choose(index);
        }
        self.focus_adjust()
    }

    /// The feather sheet's Feather: the selection feathered by `radius`
    /// canvas pixels, which the sheet offers next time. One that can't
    /// says why.
    fn feather_by(&mut self, radius: f32) -> bool {
        self.canvas.feather = radius.round().clamp(1.0, 100.0);
        self.select(SelectKey::Feather)
    }

    /// Flip horizontal (`across`) or vertical (H, Shift + H, or Layer ▸
    /// Flip): the current layer flipped in place, one undo step. Not during
    /// a press. True if it flipped.
    fn flip(&mut self, across: bool) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        let done = self.canvas.flip(Flip { across, down: !across });
        self.confirm_new = false;
        self.status = match (done, self.canvas.piece.current()) {
            (true, _) => (if across { "Flipped horizontal." } else { "Flipped vertical." }).to_owned(),
            (false, None) => "Import or open a picture first.".to_owned(),
            (false, Some(_)) => String::new(),
        };
        done
    }

    /// Layer ▸ Rasterise ([164]): the current layer's HSL, brightness and
    /// contrast and its mask baked into its pixels (`Canvas::rasterise`),
    /// one undo step. Not during a press. One that can't says why.
    fn rasterise(&mut self) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        let done = self.canvas.rasterise();
        self.confirm_new = false;
        self.status = match (done, self.canvas.piece.layer()) {
            (true, _) => "Rasterised: the mask and the adjustment are in the pixels.".to_owned(),
            (false, None) => "Import or open a picture first.".to_owned(),
            (false, Some(layer)) if layer.is_adjustment() => {
                "An adjustment layer has no pixels to rasterise.".to_owned()
            }
            (false, Some(_)) => "Nothing to rasterise: no mask or adjustment.".to_owned(),
        };
        done
    }

    /// Arrange (Mod + ] and Mod + [, with Shift to the top and the bottom):
    /// the current layer up or down the stack, one undo step. Not during a
    /// press. One that can't says why on the status line.
    fn arrange(&mut self, arrange: Arrange) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        let done = self.canvas.arrange(arrange);
        self.confirm_new = false;
        self.status = match (done, self.canvas.piece.current(), arrange) {
            (true, _, _) => self.moved(),
            (false, None, _) => "Import or open a picture first.".to_owned(),
            (false, Some(_), Arrange::Up | Arrange::Top) => format!("{} at the top already.", self.these()),
            (false, Some(_), Arrange::Down | Arrange::Bottom) => format!("{} at the bottom already.", self.these()),
        };
        done
    }

    /// Merge down (Mod + E), Merge selected (Mod + E with several),
    /// Merge visible (Mod + Shift + E) or Flatten image, from the keys or
    /// a layer row's menu ([103]): one undo step. Not during a press. One
    /// that can't says why on the status line.
    fn merge(&mut self, merge: Merge) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        let piece = &self.canvas.piece;
        let several = piece.selected().len();
        let visible = piece.doc.layers.iter().filter(|layer| layer.props.visible).count();
        let below = piece
            .current()
            .and_then(|index| index.checked_sub(1))
            .map(|index| piece.doc.layers[index].props.name.clone());
        let name = piece.layer().map(|layer| layer.props.name.clone());
        // An adjustment layer under it takes nothing in ([133]).
        let onto_adjustment =
            piece.current().and_then(|index| index.checked_sub(1)).is_some_and(|i| piece.is_adjustment(i));
        let done = self.canvas.merge(merge);
        self.confirm_new = false;
        let merge = if merge == Merge::Down && several > 1 { Merge::Selected } else { merge };
        self.status = match (done, name, merge) {
            (_, None, _) => "Import or open a picture first.".to_owned(),
            (true, Some(name), Merge::Down) => format!("Merged {name} into {}.", below.unwrap_or_default()),
            (true, _, Merge::Selected) => format!("Merged {several} layers."),
            (true, _, Merge::Visible) => format!("Merged {visible} visible layers."),
            (true, _, Merge::Flatten) => "Flattened the image.".to_owned(),
            (false, _, Merge::Down) if onto_adjustment => {
                "An adjustment layer is below: Merge down needs a layer of pixels.".to_owned()
            }
            (false, _, Merge::Down) => "Nothing below this layer to merge into.".to_owned(),
            (false, _, Merge::Selected) => "Select two layers or more to merge them.".to_owned(),
            (false, _, Merge::Visible) => "Merge visible needs two visible layers or more.".to_owned(),
            (false, _, Merge::Flatten) => String::new(),
        };
        done
    }

    /// "This layer is", or "These layers are" with several selected.
    fn these(&self) -> &'static str {
        if self.canvas.piece.selected().len() > 1 { "These layers are" } else { "This layer is" }
    }

    /// A click on the row `row` from the top ([102]): with Mod, the layer
    /// is added to the selection (and current), or taken out; with Shift,
    /// every layer from the current one to it is selected; otherwise it's
    /// the one layer selected. Not during a stroke. True if it changed.
    fn choose_row(&mut self, row: usize, command: bool) -> bool {
        if self.canvas.stroking() {
            return false;
        }
        // Rows are top first; layers bottom first.
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        let piece = &mut self.canvas.piece;
        if command {
            piece.pick(index)
        } else if self.canvas.shift.held() {
            piece.pick_range(index)
        } else {
            let changed = piece.selected() != [index];
            piece.choose(index);
            changed
        }
    }

    /// The eye on the row `row` from the top: the layer hidden or shown,
    /// and the selected ones with it if it's one of them. One undo step.
    fn toggle_row(&mut self, row: usize) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        self.canvas.piece.toggle_visible(index)
    }

    /// Duplicate (Layer ▸ Duplicate, or Mod + J with nothing selected): a copy of
    /// every selected layer above it, one undo step.
    fn duplicate_layers(&mut self) -> bool {
        let count = self.canvas.piece.selected().len();
        let done = self.canvas.duplicate_layers();
        self.confirm_new = false;
        self.status = match (done, count) {
            (false, 0) => "Import or open a picture first.".to_owned(),
            (false, _) => String::new(),
            (true, 1) => "Duplicated the layer.".to_owned(),
            (true, n) => format!("Duplicated {n} layers."),
        };
        done
    }

    /// Copy (Mod + C, Edit ▸ Copy, [189]): the selected layers whole, or
    /// with a selection what it selects of the current layer, into the
    /// clipboard. With `cut` (Mod + X), the layers are then deleted, or the
    /// selection's pixels cleared, one undo step. Nothing copied leaves the
    /// clipboard as it was. True if anything was copied.
    fn copy(&mut self, cut: bool) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        let copied = self.canvas.copy();
        self.confirm_new = false;
        let selection = self.canvas.selection().is_some();
        if copied.is_empty() {
            self.status = if self.canvas.piece.doc.layers.is_empty() {
                "Import or open a picture first.".to_owned()
            } else {
                "Nothing of the layer is selected.".to_owned()
            };
            return false;
        }
        let count = copied.len();
        self.clipboard = copied;
        self.copied_at = Some(SystemTime::now());
        if cut {
            if selection {
                self.canvas.key(CanvasKey::Select(SelectKey::Delete));
            } else {
                self.canvas.delete_layers();
            }
        }
        self.status = match (cut, selection, count) {
            (false, true, _) => "Copied the selection.".to_owned(),
            (true, true, _) => "Cut the selection.".to_owned(),
            (false, false, 1) => "Copied the layer.".to_owned(),
            (true, false, 1) => "Cut the layer.".to_owned(),
            (false, false, n) => format!("Copied {n} layers."),
            (true, false, n) => format!("Cut {n} layers."),
        };
        true
    }

    /// Paste ([189], [250]): whichever was copied last, Z's layers
    /// (`paste`) or the pictures copied in Files, which come back as
    /// `Then::Paste` to be read and landed at the view's point `at` (the
    /// view's centre without one) as dropped ones would.
    fn paste_at(&mut self, at: Option<(f32, f32)>) -> Then {
        let Some(paths) = self.files_to_paste() else {
            self.paste();
            return Then::Show;
        };
        if self.canvas.pressing() {
            return Then::Nothing;
        }
        self.confirm_new = false;
        let (width, height) = self.canvas.camera.view();
        let (x, y) = at.unwrap_or((width / 2.0, height / 2.0));
        Then::Paste(paths, self.canvas.drop_point(x, y))
    }

    /// The pictures on the file clipboard, if Paste takes them: there are
    /// some, and Z's own clipboard is empty or older than them. Only what
    /// can paste counts, so a text file copied after Z's layers leaves
    /// the layers to paste.
    fn files_to_paste(&mut self) -> Option<Vec<PathBuf>> {
        let pictures = self.files.pictures();
        self.files_pastable = !pictures.is_empty();
        if pictures.is_empty() {
            return None;
        }
        let newer = match (self.copied_at, self.files.written()) {
            (None, _) => true,
            (Some(ours), Some(theirs)) => theirs > ours,
            (Some(_), None) => false,
        };
        (self.clipboard.is_empty() || newer).then_some(pictures)
    }

    /// Reads the file clipboard again ([250]): true if whether it holds
    /// pictures changed, so Paste should grey or not.
    fn paste_check(&mut self) -> bool {
        let pastable = !self.files.pictures().is_empty();
        pastable != std::mem::replace(&mut self.files_pastable, pastable)
    }

    /// Paste (Mod + V, Edit ▸ Paste, [189]) of Z's own clipboard as new
    /// layers above the current one, in place, selected, one undo step.
    /// Twice gives two copies. True if it pasted.
    fn paste(&mut self) -> bool {
        let done = self.canvas.paste(&self.clipboard);
        self.confirm_new = false;
        self.status = match (done, self.clipboard.len()) {
            (_, 0) => "Nothing to paste: copy first.".to_owned(),
            (false, _) => String::new(),
            (true, 1) => "Pasted a layer.".to_owned(),
            (true, n) => format!("Pasted {n} layers."),
        };
        done
    }

    /// Delete (Layer ▸ Delete): every selected layer goes, one undo step.
    fn delete_layers(&mut self) -> bool {
        let count = self.canvas.piece.selected().len();
        let done = self.canvas.delete_layers();
        self.confirm_new = false;
        self.status = match (done, count) {
            (false, 0) => "Import or open a picture first.".to_owned(),
            (false, _) => String::new(),
            (true, 1) => "Deleted the layer.".to_owned(),
            (true, n) => format!("Deleted {n} layers."),
        };
        done
    }

    /// A layer row dragged from the row `from` and dropped at the row `to`,
    /// both from the top: the layer moves there in the stack and is the
    /// current layer, or, if it's selected, every selected layer moves
    /// with it ([102]); one undo step. Not during a press.
    fn move_row(&mut self, from: usize, to: usize) -> bool {
        // Rows are top first; layers bottom first.
        let count = self.canvas.piece.doc.layers.len();
        let (Some(from), Some(to)) = (count.checked_sub(from + 1), count.checked_sub(to + 1)) else { return false };
        let done = self.canvas.move_layer(from, to);
        if done {
            self.confirm_new = false;
            self.status = self.moved();
        }
        done
    }

    /// The settings panel's row `row` (a tool, or the selection tools'
    /// group) shown or hidden on the bar ([105], [130]): kept in `z.json` at
    /// once.
    fn toggle_tool_row(&mut self, row: usize) -> bool {
        let Some(&slot) = self.toolbar.order().get(row) else { return false };
        let done = self.toolbar.toggle(row);
        let name = slot.name();
        self.status = match done {
            Ok(false) => return false,
            Ok(true) if self.toolbar.is_shown(slot) => format!("{name} is back on the tool bar."),
            Ok(true) => format!("Took {name} off the tool bar: {} still picks it up.", slot.key()),
            Err(e) => format!("Couldn't keep the tool bar: {e}"),
        };
        true
    }

    /// A row dragged from `from` to `to` in the settings panel: its tool,
    /// or the group, moves there on the bar, kept in `z.json` at once.
    fn move_tool_row(&mut self, from: usize, to: usize) -> bool {
        let Some(&slot) = self.toolbar.order().get(from) else { return false };
        let count = self.toolbar.order().len();
        self.status = match self.toolbar.move_slot(from, to) {
            Ok(false) => return false,
            Ok(true) => format!("Moved {} to {} of {count} on the tool bar.", slot.name(), to + 1),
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

    /// The status line after a move in the stack: the current layer's name
    /// and where it is now, counted from the top as the rows are.
    fn moved(&self) -> String {
        let piece = &self.canvas.piece;
        let count = piece.doc.layers.len();
        let selected = piece.selected().len();
        if selected > 1 {
            return format!("Moved {selected} layers.");
        }
        match (piece.layer(), piece.current()) {
            (Some(layer), Some(index)) => {
                format!("Moved {} to {} of {count}.", layer.props.name, count - index)
            }
            _ => String::new(),
        }
    }

    /// Mirror on or off (Y, or Image ▸ Mirror). Not during a press.
    fn toggle_mirror(&mut self) -> bool {
        let on = !self.canvas.piece.mirror.on;
        let done = self.canvas.set_mirror(on);
        if done {
            self.status = if on { "Mirror on: twins follow each other." } else { "Mirror off: twins are independent." }
                .to_owned();
        }
        done
    }

    /// Mirror's axis, by its index in `Axis::ALL`: what Mirror duplicate
    /// flips across next. Twins already linked keep their own.
    fn choose_axis(&mut self, index: usize) -> bool {
        let Some(&axis) = Axis::ALL.get(index) else { return false };
        let changed = self.canvas.piece.mirror.axis != axis;
        self.canvas.piece.mirror.axis = axis;
        changed
    }

    /// Mirror duplicate (Shift + Y, or Image ▸ Mirror): flipped twins
    /// of the current layer across the axis, linked, one undo step, and
    /// Mirror on. One that can't says why on the status line.
    fn mirror_duplicate(&mut self) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        let done = self.canvas.mirror_duplicate();
        self.confirm_new = false;
        let piece = &self.canvas.piece;
        self.status = match (done, piece.current()) {
            (true, _) => format!("Mirrored {}: twins linked.", piece.mirror.axis.name().to_lowercase()),
            (false, None) => "Import or open a picture first.".to_owned(),
            (false, Some(_)) => "This layer has twins already.".to_owned(),
        };
        done
    }

    /// A click on a layer row's thumbnail, the row `row` from the top, as
    /// Photoshop's Layers panel takes it ([96]). With Mod (`command`) the
    /// layer's pixels, or its mask, load as the selection (Shift adds, Alt
    /// subtracts, both intersect) and nothing else changes. Otherwise the
    /// layer is chosen and its pixels or its mask (`mask`) targeted; on a
    /// mask, Shift disables or enables it (one undo step) and Alt views it
    /// alone, or the piece again. Not during a stroke. True when something
    /// changed.
    fn thumb(&mut self, row: usize, mask: bool, command: bool) -> bool {
        if self.canvas.stroking() {
            return false;
        }
        // Rows are top first; layers bottom first.
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        self.confirm_new = false;
        self.status = String::new();
        let (shift, alt) = (self.canvas.shift.held(), self.canvas.alt.held());
        if command {
            let how = zyme_canvas::canvas::combining(shift, alt, Combine::Replace);
            let loaded = self.canvas.load_selection(index, mask, how);
            if !loaded && how == Combine::Replace {
                self.status = "Nothing there to select.".to_owned();
            }
            return loaded;
        }
        self.canvas.piece.choose(index);
        if mask && shift {
            return self.mask_op(MaskOp::Toggle);
        }
        self.canvas.piece.target_mask(mask);
        if mask && alt {
            self.view_mask();
        } else {
            // Targeting anything else leaves the mask's view.
            self.canvas.piece.view_mask(false);
        }
        true
    }

    /// Views the current layer's mask alone, or the piece again, and says
    /// so. Needs a mask.
    fn view_mask(&mut self) -> bool {
        let piece = &mut self.canvas.piece;
        if !piece.layer().is_some_and(|layer| layer.mask.is_some()) {
            self.status = "This layer has no mask.".to_owned();
            return false;
        }
        let on = !piece.viewing_mask();
        piece.view_mask(on);
        self.status = if on { "Viewing the mask alone: Alt + click it, or \\, to go back." } else { "" }.to_owned();
        true
    }

    /// The options bar's Mask, while something is selected ([96]): with no
    /// mask, one revealing the selection, or with none all white; with Alt
    /// held, hiding it instead (Photoshop's Alt + click). A layer that has a
    /// mask gets the selection as its mask. One undo step.
    fn add_mask(&mut self) -> bool {
        let has = self.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some());
        let op = match (has, self.canvas.alt.held()) {
            (true, _) => MaskOp::FromSelection,
            (false, false) => MaskOp::Add,
            (false, true) => MaskOp::AddHidden,
        };
        self.mask_op(op)
    }

    /// Loads the current layer's mask as the selection (Layer ▸ Mask ▸
    /// Load as selection; Shift adds, Alt subtracts, both intersect).
    fn mask_to_selection(&mut self) -> bool {
        let Some(index) = self.canvas.piece.current() else { return false };
        let how = zyme_canvas::canvas::combining(self.canvas.shift.held(), self.canvas.alt.held(), Combine::Replace);
        self.canvas.load_selection(index, true, how)
    }

    /// The selection tools' mode: how a selection meets the one there is
    /// with no modifier held, by its index in `COMBINES`.
    fn choose_combine(&mut self, index: usize) -> bool {
        let Some(&how) = COMBINES.get(index) else { return false };
        let changed = self.canvas.combine != how;
        self.canvas.combine = how;
        changed
    }

    /// A command on the current layer's mask (`Canvas::mask_op`), from
    /// Layer ▸ Mask and its keys. One that can't act says why on the status line. True
    /// when something changed.
    fn mask_op(&mut self, op: MaskOp) -> bool {
        let done = self.canvas.mask_op(op);
        self.confirm_new = false;
        // An adjustment layer's mask inverted ([155], Hide all from one
        // that covers the canvas): the Brush in hand with white, to paint
        // the effect back in where it's wanted.
        if done && op == MaskOp::Invert && self.canvas.effect().is_some() {
            self.hold_brush(255);
        }
        // A new mask ([165]): targeted, and the Brush in hand with the
        // colour that undoes its bulk, white on a hiding mask and black on a
        // revealing one, so the next stroke paints it.
        if done && matches!(op, MaskOp::Add | MaskOp::AddHidden) {
            self.canvas.piece.target_mask(true);
            self.hold_brush(if op == MaskOp::AddHidden { 255 } else { 0 });
        }
        let layer = self.canvas.piece.layer();
        self.status = match (done, op) {
            _ if self.canvas.pressing() => String::new(),
            (true, MaskOp::Toggle) => {
                let on = layer.and_then(|layer| layer.mask.as_ref()).is_some_and(|mask| mask.enabled);
                if on { "Mask on." } else { "Mask off: it hides nothing." }.to_owned()
            }
            (true, _) => String::new(),
            (false, _) if layer.is_none() => "Import or open a picture first.".to_owned(),
            (false, MaskOp::Add | MaskOp::AddHidden) => "This layer has a mask already.".to_owned(),
            (false, MaskOp::FromSelection) if self.canvas.selection().is_none() => "Nothing is selected.".to_owned(),
            (false, MaskOp::FromSelection) => "The mask is the selection already.".to_owned(),
            (false, _) => "This layer has no mask.".to_owned(),
        };
        done
    }

    /// Export as PNG ([127]): what the worker needs to write the whole
    /// canvas, flattened, at `stamp`, named after the piece (`untitled`
    /// until it's saved). A copy of the piece goes, and the worker
    /// flattens it. With no layer, says so and writes nothing.
    fn export(&mut self, stamp: String) -> Option<export::Job> {
        if self.exporting || self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        let piece = &self.canvas.piece;
        if piece.layer().is_none() {
            self.status = "Import or open a picture first.".to_owned();
            return None;
        }
        let name = piece
            .saved_to
            .as_ref()
            .and_then(|path| path.file_stem())
            .map_or_else(|| UNTITLED.to_owned(), |stem| export::stem_or(&stem.to_string_lossy(), UNTITLED));
        // Guides ([482]) are never exported.
        let what = export::What::Canvas(piece.doc.without_guides());
        self.export_to(what, name, stamp)
    }

    /// Export as PNG of a Custom theme's sheet ([482], a piece with
    /// guides, made from the template): the piece without its guides, and
    /// where the save dialog first offers to write it, `~/Themes/<piece
    /// name>.png`, where Settings finds a theme. The author may name it or
    /// put it anywhere else there. `None`, saying why, as `export` does.
    fn export_sheet(&mut self) -> Option<(zyme_format::Document, PathBuf)> {
        if self.exporting || self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        let piece = &self.canvas.piece;
        if piece.layer().is_none() {
            self.status = "Import or open a picture first.".to_owned();
            return None;
        }
        let Some(themes) = zyme_app::custom_theme::user_folder() else {
            self.status = "No home folder to export to.".to_owned();
            return None;
        };
        let name = piece
            .saved_to
            .as_ref()
            .and_then(|path| path.file_stem())
            .map_or_else(|| UNTITLED.to_owned(), |stem| export::stem_or(&stem.to_string_lossy(), UNTITLED));
        self.exporting = true;
        Some((piece.doc.without_guides(), themes.join(format!("{name}.png"))))
    }

    /// The sheet's save dialog was cancelled: nothing written.
    fn sheet_not_exported(&mut self) {
        self.exporting = false;
    }

    /// Export layer as PNG ([91]): what the worker needs to write the
    /// selection's part of the current layer, or the whole layer, at
    /// `stamp`. Nothing to write (no layer, nothing showing) says so on
    /// the status line and writes nothing.
    fn export_layer(&mut self, stamp: String) -> Option<export::Job> {
        if self.exporting || self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        let Some(layer) = self.canvas.piece.layer() else {
            self.status = "Import or open a picture first.".to_owned();
            return None;
        };
        let name = export::stem(&layer.props.name);
        let Some(pixels) = self.canvas.part() else {
            self.status = if self.canvas.selection().is_some() {
                "Nothing of this layer shows in the selection: nothing exported.".to_owned()
            } else {
                "Nothing of this layer shows: nothing exported.".to_owned()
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

    /// Cut out subject: what the worker needs to find the current layer's
    /// subject, the layer copied as it shows. A newer request supersedes
    /// any still out. Not during a press; with no layer, says so.
    fn cut_out(&mut self) -> Option<subject::Job> {
        if self.canvas.pressing() {
            return None;
        }
        self.confirm_new = false;
        let Some(layer) = self.canvas.piece.layer() else {
            self.status = "Import or open a picture first.".to_owned();
            return None;
        };
        let pixels = layer.masked().into_owned();
        let at = (layer.props.x, layer.props.y);
        self.status = format!("Cutting out the subject of {}…", layer.props.name);
        self.requests += 1;
        self.cutting = Some(self.requests);
        self.landed = None;
        Some(subject::Job { id: self.requests, pixels, at, canvas: self.canvas.piece.size() })
    }

    /// The model is downloading its weights for request `id`: its own
    /// line (which names the folder) goes to stderr, a short one to the
    /// status line.
    fn cut_notice(&mut self, id: u64, line: &str) {
        eprintln!("zyme-z: {line}");
        if self.cutting == Some(id) {
            self.status = "Downloading the cutout model (4.6 MB, once), then cutting out…".to_owned();
        }
    }

    /// A cut-out came back: unless a newer one superseded it, its subject
    /// becomes the selection (at the release, if a press is under way).
    /// True when the selection changed.
    fn cut_done(&mut self, done: subject::Done) -> bool {
        if self.cutting != Some(done.id) {
            return false;
        }
        self.cutting = None;
        match done.result {
            Err(e) => {
                self.status = format!("Couldn't cut out the subject: {e}");
                false
            }
            Ok(mask) => self.cut_lands(done.canvas, mask),
        }
    }

    /// A cut-out's mask replaces the selection, or waits for the press
    /// under way to end. True when the selection changed.
    fn cut_lands(&mut self, canvas: (u32, u32), mask: image::GrayImage) -> bool {
        if canvas != self.canvas.piece.size() {
            self.status = "The canvas changed size while cutting out: nothing selected.".to_owned();
            return false;
        }
        if mask.iter().all(|&value| value == 0) {
            self.status = "No subject found in this layer: the selection is as it was.".to_owned();
            return false;
        }
        if self.canvas.pressing() {
            self.landed = Some((canvas, mask));
            return false;
        }
        let selected = self.canvas.select(mask, Combine::Replace);
        if selected {
            self.status = "Subject selected: refine it, then Cut up or Copy up.".to_owned();
        }
        selected
    }

    /// A press ended: a cut-out that came back during it is selected now,
    /// and Deeper's answer laid. True when the piece or the selection
    /// changed.
    fn settle(&mut self) -> bool {
        let cut = match self.landed.take() {
            Some((canvas, mask)) => self.cut_lands(canvas, mask),
            None => false,
        };
        let deepened = self.deepened.take().is_some_and(|done| self.deeper_lands(done));
        cut || deepened
    }

    /// Image ▸ Deeper ([469]): its frame laid over the canvas, the Shape
    /// tool taken up to hold it. Not during a press, while it works, or
    /// with no layer, which it says.
    fn deeper(&mut self) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.confirm_new = false;
        if self.deepening.is_some() {
            self.status = "Deeper is already working: Esc cancels it.".to_owned();
            return false;
        }
        if self.canvas.piece.doc.layers.is_empty() {
            self.status = "Import or open a picture first.".to_owned();
            return false;
        }
        if !self.choose_tool(Kind::Shape) {
            return false;
        }
        let size = self.canvas.piece.size();
        self.canvas.lay_frame_with(deeper::stencil(), deeper::opening(size), deeper::framing(size));
        self.status =
            "Deeper: move the frame and scale it by its corners; Enter upscales it to the canvas, Esc drops it."
                .to_owned();
        true
    }

    /// Enter on Deeper's frame: the frame lifted and the document as it
    /// stands handed to the thread (`deeper::Job`), the status line saying
    /// so. A newer request supersedes any still out. None during a press
    /// or with no frame.
    fn deeper_commit(&mut self) -> Option<deeper::Job> {
        if self.canvas.pressing() {
            return None;
        }
        let frame = self.canvas.lift_frame()?;
        self.requests += 1;
        self.deepening = Some(self.requests);
        self.deepened = None;
        let size = self.canvas.piece.size();
        let (width, height) = (frame.size.0.round(), frame.size.1.round());
        self.status = format!("Deeper: upscaling {width} × {height} to {} × {}…  Esc cancels.", size.0, size.1);
        Some(deeper::Job { id: self.requests, doc: self.canvas.piece.doc.clone(), frame, opener: self.upscaler })
    }

    /// Esc on Deeper: its frame dropped, or its work cancelled (its answer
    /// dropped when it comes); the document as it was.
    fn deeper_cancel(&mut self) -> bool {
        let dropped = self.canvas.lift_frame().is_some();
        let cancelled = self.deepening.take().is_some();
        self.deepened = None;
        if cancelled {
            self.status = "Deeper cancelled: the document is as it was.".to_owned();
        } else if dropped {
            self.status = String::new();
        }
        dropped || cancelled
    }

    /// Deeper's answer came back: unless it was cancelled or superseded,
    /// it replaces the document (at the release, if a press is under
    /// way). True when the piece changed.
    fn deeper_done(&mut self, done: deeper::Done) -> bool {
        if self.deepening != Some(done.id) {
            return false;
        }
        self.deepening = None;
        if self.canvas.pressing() {
            self.deepened = Some(done);
            return false;
        }
        self.deeper_lands(done)
    }

    /// Deeper's thread `id` stopped with no answer: nothing changed.
    fn deeper_stopped(&mut self, id: u64) {
        if self.deepening == Some(id) {
            self.deepening = None;
            self.status = "Deeper stopped: the document is as it was.".to_owned();
        }
    }

    /// Deeper's answer as the whole document, one layer, one undo step.
    fn deeper_lands(&mut self, done: deeper::Done) -> bool {
        if done.size != self.canvas.piece.size() {
            self.status = "The canvas changed size while Deeper worked: nothing changed.".to_owned();
            return false;
        }
        let from = self.canvas.piece.doc.derived_from.clone();
        let layer = deeper::layer(done.pixels, from.as_deref());
        if !self.canvas.replace_with(layer) {
            return false;
        }
        self.status = match done.plain {
            None => "Deeper: the frame upscaled to the canvas, one layer.".to_owned(),
            Some(why) => format!("Deeper enlarged the frame plainly, without the model: {why}."),
        };
        true
    }

    /// A selection operation (`Canvas::selecting`), from its key or a
    /// menu. One that can't act says why on the status line. True when
    /// something changed.
    fn select(&mut self, key: SelectKey) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        // Z's cut is a masked copy of the whole layer ([85]).
        let done = match key {
            SelectKey::Cut => self.canvas.cut_masked(),
            _ => self.canvas.selecting(key),
        };
        self.confirm_new = false;
        self.status = match (done, key) {
            (true, _) | (false, SelectKey::Deselect) => String::new(),
            (false, _) if self.canvas.selection().is_none() => "Nothing is selected.".to_owned(),
            (false, _) if self.canvas.piece.layer().is_none() => "Import or open a picture first.".to_owned(),
            (false, _) => "Nothing of this layer is selected.".to_owned(),
        };
        done
    }

    /// Draws a picture from the input folder as `io.json` has it now (read
    /// again if it changed), or from `~/Zyme` if that folder is
    /// missing. What it says goes on the status line: an empty folder, or
    /// the fallback.
    fn draw(&mut self) -> Result<Option<Drawn>, String> {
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

    /// A picture read from `from` (drawn or chosen) lands as the top layer,
    /// named after its file, its path as its lineage. True when it's the
    /// first of the piece, which starts it from a fit.
    fn land(&mut self, from: &Drawn, read: Result<RgbaImage, String>) -> bool {
        self.importing = false;
        let name = from.path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        match read {
            Ok(pixels) => {
                // A fallback note from the draw stays; anything else clears.
                // A piece is one picture here, flattened: a board's scaled,
                // turned and flipped pictures ([123]) come baked in.
                if transformed(&from.path) {
                    self.status = format!("Opened {name} flattened: its pictures' scale, turn and flip are baked in.");
                }
                let first = self.blank();
                self.canvas.piece.place(name, pixels, from.derived_from.clone());
                if first {
                    self.canvas.camera.fit();
                    return true;
                }
            }
            Err(e) => self.status = format!("Couldn't read {name}: {e}"),
        }
        false
    }

    /// A `.zyme` piece read whole (`piece::open`) opens as the piece
    /// itself ([133]): its layers, masks and adjustment layers live, the
    /// canvas its size, and Save writes back to it. Only onto an empty
    /// canvas (`opens_whole`), so nothing is lost. True when it opened,
    /// which starts it from a fit.
    fn open_piece(&mut self, from: &Drawn, read: Result<zyme_format::Document, String>) -> bool {
        self.importing = false;
        let name = from.path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        match read {
            Ok(doc) => {
                self.canvas.open(doc, from.path.clone());
                self.confirm_new = false;
                true
            }
            Err(e) => {
                self.status = format!("Couldn't read {name}: {e}");
                false
            }
        }
    }

    /// Nothing on the canvas but what New made ([485]): no layer at all, or
    /// only the Paper it starts with, untouched and never saved.
    fn blank(&self) -> bool {
        let piece = &self.canvas.piece;
        match piece.doc.layers.as_slice() {
            [] => true,
            [paper] => paper.props.name == zyme_format::PAPER && !piece.unsaved && piece.saved_to.is_none(),
            _ => false,
        }
    }

    /// A `.zyme` at `path` opens as the piece rather than landing as a
    /// layer, flattened ([133]): the canvas is blank (`blank`), so there's nothing
    /// to lose, and it isn't a board whose pictures are scaled, turned or
    /// flipped, which Z bakes in as it always has.
    fn opens_whole(&self, path: &Path) -> bool {
        self.blank() && !self.canvas.piece.unsaved && zyme_format::is_bundle(path) && !transformed(path)
    }

    /// Pictures dropped on the canvas ([116]) or pasted from Files ([250],
    /// `what` says which), read and fitted (`piece::read_dropped`), with
    /// how many files couldn't be: they land at canvas point `at` as new
    /// layers, one undo step, and the status line says how many were
    /// skipped. True if any landed.
    fn landed(&mut self, pictures: Vec<piece::Dropped>, skipped: usize, at: (i32, i32), what: &str) -> bool {
        let read = pictures.len();
        let boards = pictures.iter().filter(|picture| transformed(Path::new(&picture.derived_from))).count();
        let landed = self.canvas.drop_layers(pictures, at);
        let files = if skipped == 1 { "1 file".to_owned() } else { format!("{skipped} files") };
        self.status = match (landed, read, skipped) {
            (true, _, 0) | (false, 0, 0) => String::new(),
            (true, _, _) => format!("Skipped {files} Z can't open."),
            (false, 0, _) => format!("Nothing added: Z can't open the {files} {what}."),
            (false, _, _) => "Nothing added: let go of the canvas first.".to_owned(),
        };
        if landed && boards > 0 {
            let note = "Flattened: a board's scaled, turned and flipped pictures are baked in.";
            self.status = if self.status.is_empty() { note.to_owned() } else { format!("{} {note}", self.status) };
        }
        landed
    }

    /// New: on an unsaved piece the first press only warns; otherwise
    /// it's time to ask for the size. True when the size sheet should open.
    fn new_piece(&mut self) -> bool {
        if self.canvas.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return false;
        }
        true
    }

    /// The size sheet made a new piece `size`: the old one ends, the camera
    /// fits the new one, and New offers this size next time.
    fn make_new(&mut self, size: (u32, u32)) {
        self.canvas.start(zyme_format::Document::on_paper(size.0, size.1));
        self.confirm_new = false;
        self.status = match self.sizes.remember(size) {
            Ok(()) => String::new(),
            Err(e) => format!("Couldn't remember the size: {e}"),
        };
    }

    /// Canvas size: the piece becomes `size`, held at `anchor`, one undo
    /// step. Not while a press is under way. True if it changed.
    fn canvas_size(&mut self, size: (u32, u32), anchor: Anchor) -> bool {
        let before = self.canvas.piece.size();
        let changed = self.canvas.resize_canvas(size, anchor);
        if changed {
            self.confirm_new = false;
            self.status = format!("Canvas {} → {}", size::label(before), size::label(size));
        }
        changed
    }
}

/// The picture named on the command line: the first argument that isn't a
/// flag (`--bench`).
fn named_picture(args: impl Iterator<Item = std::ffi::OsString>) -> Option<PathBuf> {
    args.map(PathBuf::from).find(|arg| !arg.to_str().is_some_and(|arg| arg.starts_with('-')))
}

/// What a chosen file records as its lineage: its path, as a drawn one does.
fn chosen(path: PathBuf) -> Drawn {
    let derived_from = path.to_string_lossy().into_owned();
    Drawn { path, derived_from }
}

/// The options bar's line for a brush on a targeted mask ([153]): the
/// Brush's greys and keys, or what the brush does to the mask. Empty off
/// a mask's brushes; the bar shows it only on one.
fn mask_hint(tool: Kind, greys: Greys) -> String {
    let painting = match greys.fore {
        0 => "black hides",
        255 => "white reveals",
        _ => "grey shows in part",
    };
    match tool {
        Kind::Brush => format!("Painting the mask: {painting}. X swaps black and white, Shift + D resets."),
        Kind::Erase => "Painting the mask: Erase hides, as black does.".to_owned(),
        Kind::Noise => "Painting the mask: Dust lays grain on it.".to_owned(),
        Kind::Blur => "Painting the mask: Blur softens its edge.".to_owned(),
        Kind::Smudge => "Painting the mask: Smieer smears it.".to_owned(),
        _ => String::new(),
    }
}

/// Move's line under its settings: what its handles, the corners and the
/// keys do ([90]), and how a click picks or puts the handles away ([129]).
fn move_hint() -> String {
    format!(
        "Drag to move; a handle resizes (Shift keeps the aspect). Drag just outside a corner to turn (Shift snaps to 15°); {MOD} + drag a corner distorts it, {MOD} + Shift skews. H flips horizontal, Shift + H vertical. Double-click a layer to pick it; click where none shows to hide the handles."
    )
}

/// The selection tool in hand's line under its settings: how its press
/// and its modifiers work.
fn selector_hint(tool: Kind, trace: Trace) -> String {
    match tool {
        Kind::Lasso if trace == Trace::Magnetic => format!(
            "Click on an edge, then move along it: the outline snaps to the strongest edge within the width, anchoring as it goes. Click to anchor, Backspace takes the last anchor off; click the start, or Enter, to close. Esc cancels. Shift adds, {MOD} subtracts, both intersect."
        ),
        Kind::Shape => format!(
            "Drag out a shape (Shift keeps its aspect). Drag inside to move it, a handle to scale it, the knob to turn it (Shift snaps). Enter selects it as the mode says; Shift + Enter adds, {MOD} + Enter subtracts, both intersect. Esc drops it."
        ),
        Kind::Quick => format!(
            "Paint over what to take: it grows over like colour and stops at strong edges. It adds; {MOD} subtracts. [ ] or Shift + drag sizes it."
        ),
        Kind::Wand => {
            format!("Click to select by colour from the current layer. Shift adds, {MOD} subtracts, both intersect.")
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

/// Puts everything but the canvas on screen, the Brush first given back
/// if no mask is targeted (`settle_brush`).
fn show(app: &App, studio: &mut Studio) {
    studio.settle_brush();
    let studio = &*studio;
    // As arranged in the settings ([105]); `index` is the tool's place in
    // `tools::ALL`, whatever its place on the bar. The selection tools are
    // one Select slot ([166]), its kind chosen on the options bar.
    let in_hand = studio.member();
    let face = studio.toolbar.face();
    // The Brush only while a mask is targeted ([153]).
    let on_mask = studio.canvas.piece.on_mask();
    let tools: Vec<ToolButton> = studio
        .toolbar
        .shown()
        .filter(|&slot| on_mask || slot != Slot::Tool(Kind::Brush))
        .map(|slot| match slot {
            Slot::Tool(tool) => ToolButton {
                index: tools::index(tool),
                name: tools::name(tool).into(),
                key: tools::key(tool).into(),
                active: tool == studio.canvas.tool(),
                group: false,
                docs: slot.docs().into(),
                hint: slot.hint().into(),
            },
            Slot::Select => ToolButton {
                index: -1,
                name: slot.name().into(),
                key: slot.key().into(),
                active: in_hand.is_some(),
                group: true,
                docs: slot.docs().into(),
                hint: slot.hint().into(),
            },
        })
        .collect();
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
    app.set_select_face(face.id().into());
    app.set_select_kind(in_hand.map_or("", Member::name).into());
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    let tool_name = if in_hand.is_some() { Slot::Select.name() } else { tools::name(studio.canvas.tool()) };
    app.set_tool_name(tool_name.into());
    show_tool(app, &studio.canvas);
    app.set_blur(studio.canvas.tool() == Kind::Blur);
    let settings = studio.canvas.settings();
    app.set_softness(settings.softness);
    // The Brush's Hardness is the other way round from Softness ([153]).
    app.set_hardness(1.0 - settings.softness);
    show_tips(app, studio);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);
    app.set_can_import(!studio.importing);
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
    app.set_can_undo(piece.can_undo());
    app.set_can_redo(piece.can_redo());
    show_paste(app, studio);
    app.set_cutting(studio.cutting.is_some());
    app.set_has_selection(studio.canvas.selection().is_some());
    app.set_combine(COMBINES.iter().position(|&how| how == studio.canvas.combine).map_or(0, |i| i as i32));
    app.set_quick(studio.canvas.tool() == Kind::Quick);
    app.set_viewing_mask(studio.canvas.piece.viewing_mask());
    let lasso = studio.canvas.tool() == Kind::Lasso;
    let trace = studio.canvas.lasso.trace;
    app.set_polygon(lasso && trace == Trace::Polygon);
    app.set_magnetic(lasso && trace == Trace::Magnetic);
    app.set_magnet_width(studio.canvas.lasso.magnet.width);
    app.set_contrast(f32::from(studio.canvas.lasso.magnet.contrast));
    let canvas = &studio.canvas;
    let (finish, tolerance) = match canvas.tool() {
        Kind::Lasso => (canvas.lasso.finish, 0),
        Kind::Quick => (canvas.quick.finish, canvas.quick.tolerance),
        Kind::Wand => (canvas.wand.finish, canvas.wand.tolerance),
        _ => (canvas.marquee.finish, 0),
    };
    app.set_edge_feather(finish.feather);
    app.set_anti_alias(finish.anti_alias);
    app.set_region(matches!(canvas.tool(), Kind::Quick | Kind::Wand));
    app.set_wand(canvas.tool() == Kind::Wand);
    app.set_tolerance(f32::from(tolerance));
    app.set_contiguous(canvas.wand.contiguous);
    app.set_selector_hint(selector_hint(canvas.tool(), trace).into());
    app.set_shape(canvas.tool() == Kind::Shape);
    app.set_move_tool(canvas.tool() == Kind::Move);
    app.set_move_hint(move_hint().into());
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
    app.set_shape_softness(studio.softness);
    app.set_shapes_folder(studio.shapes.dir().map(pretty).unwrap_or_else(|| "no home folder".to_owned()).into());
    let piece = &studio.canvas.piece;
    let on_mask = piece.on_mask();
    let mask = piece.layer().and_then(|layer| layer.mask.as_ref());
    app.set_on_mask(on_mask);
    app.set_has_mask(mask.is_some());
    app.set_mask_on(mask.is_some_and(|mask| mask.enabled));
    let greys = studio.canvas.greys;
    app.set_paint(studio.canvas.tool() == Kind::Brush);
    app.set_fore_grey(Color::from_rgb_u8(greys.fore, greys.fore, greys.fore));
    app.set_back_grey(Color::from_rgb_u8(greys.back, greys.back, greys.back));
    app.set_mask_hint(mask_hint(studio.canvas.tool(), greys).into());

    let layers = &studio.canvas.piece.doc.layers;
    let canvas_size = studio.canvas.piece.size();
    let rows: Vec<LayerRow> = layers
        .iter()
        .enumerate()
        .rev()
        .map(|(index, layer)| {
            let current = studio.canvas.piece.current() == Some(index);
            // An adjustment layer's mask covers the canvas, and it has no
            // pixels: its row shows a glyph and the mask ([140]).
            let bounds = if layer.is_adjustment() { canvas_size } else { layer.pixels().dimensions() };
            let mask_thumb = layer.mask.as_ref().map(|mask| thumb::mask(mask, bounds)).unwrap_or_default();
            LayerRow {
                name: layer.props.name.as_str().into(),
                blend: blend_name(layer.props.blend).into(),
                current,
                selected: studio.canvas.piece.is_selected(index),
                visible: layer.props.visible,
                thumb: if layer.is_adjustment() {
                    mask_thumb.clone()
                } else {
                    thumb::pixels(layer.pixels(), layer.props.adjust)
                },
                has_mask: layer.mask.is_some(),
                mask_thumb,
                mask_on: layer.mask.as_ref().is_some_and(|mask| mask.enabled),
                on_mask: current && on_mask,
                twin: studio.canvas.piece.twin(index).is_some(),
                adjusted: !layer.props.adjust.is_none(),
                adjustment: effects::kind(layer.effect),
            }
        })
        .collect();
    // The rows changed in place when their number didn't, so a row's drag
    // under way ([117]) keeps its row and finishes.
    let shown = app.get_layers();
    match shown.as_any().downcast_ref::<VecModel<LayerRow>>() {
        Some(model) if model.row_count() == rows.len() => {
            for (index, row) in rows.into_iter().enumerate() {
                model.set_row_data(index, row);
            }
        }
        _ => app.set_layers(ModelRc::new(VecModel::from(rows))),
    }
    app.set_blend(
        studio
            .canvas
            .piece
            .layer()
            .and_then(|layer| BLENDS.iter().position(|&b| b == layer.props.blend))
            .map_or(-1, |i| i as i32),
    );
    // The Adjust section shows the current layer's, whole numbers ([131]).
    let adjust = studio.adjust();
    app.set_adjust_hue(adjust.hue.round());
    app.set_adjust_saturation(adjust.saturation.round());
    app.set_adjust_lightness(adjust.lightness.round());
    app.set_adjust_brightness(adjust.brightness.round());
    app.set_adjust_contrast(adjust.contrast.round());
    // On an adjustment layer, its own settings instead ([140]).
    let effect = studio.canvas.effect();
    app.set_effect_kind(effects::kind(effect));
    app.set_effect_title(effect.map_or("", effects::title).into());
    let [a, b, c] = studio.effect_values().unwrap_or_default();
    app.set_effect_a(a);
    app.set_effect_b(b);
    app.set_effect_c(c);
    let hint = effect.and_then(|effect| effects::painting(effect, studio.canvas.tool(), greys.fore));
    app.set_painting_hint(hint.unwrap_or_default().into());
    // The slider shows the current layer's opacity, whatever the others'.
    app.set_layer_opacity(studio.canvas.piece.layer().map_or(100.0, |layer| (layer.props.opacity * 100.0).round()));
    app.set_several(studio.canvas.piece.selected().len() > 1);
    // What the layer rows' menu can do ([103]).
    // Into a layer of pixels: an adjustment layer below takes nothing in.
    let piece = &studio.canvas.piece;
    app.set_can_merge_down(
        piece.current().and_then(|index| index.checked_sub(1)).is_some_and(|i| !piece.is_adjustment(i)),
    );
    app.set_can_merge_visible(layers.iter().filter(|layer| layer.props.visible).count() > 1);
    let mirror = studio.canvas.piece.mirror;
    app.set_mirror_on(mirror.on);
    app.set_mirror_axis(Axis::ALL.iter().position(|&axis| axis == mirror.axis).map_or(0, |i| i as i32));
    let (vertical, horizontal) = studio.canvas.mirror_guide();
    let state = app.global::<CanvasState>();
    state.set_mirror_vertical(vertical);
    state.set_mirror_horizontal(horizontal);
    show_lattice(app, &studio.canvas);
    show_grips(app, &studio.canvas);
    app.set_status(studio.status.as_str().into());
    app.set_size_label(size::label(studio.canvas.piece.size()).into());
    show_folders(app, studio);
}

/// A size as the sheet offers it: its name and its sides as the fields
/// write them.
fn size_row(name: &str, (width, height): (u32, u32)) -> SizePreset {
    SizePreset { name: name.into(), width: width.to_string().into(), height: height.to_string().into() }
}

/// The recent sizes, each named as the fields write it.
fn size_rows(sizes: &[(u32, u32)]) -> Vec<SizePreset> {
    sizes.iter().map(|&size| size_row(&size::label(size), size)).collect()
}

/// Opens the size sheet: for Canvas size (`anchored`), at the piece's size
/// with the anchor in the middle; for New, at the size last made from New
/// in Z or Promise, offering the recent ones beside it ([248]).
fn open_size_sheet(app: &App, studio: &Studio, anchored: bool) {
    let recent = if anchored { Vec::new() } else { studio.sizes.recent() };
    let (width, height) =
        if anchored { studio.canvas.piece.size() } else { recent.first().copied().unwrap_or(size::DEFAULT) };
    app.set_size_recent(ModelRc::new(VecModel::from(size_rows(&recent))));
    app.set_size_anchored(anchored);
    app.set_size_width(width.to_string().into());
    app.set_size_height(height.to_string().into());
    app.set_size_anchor(Anchor::CENTRE.index() as i32);
    app.set_size_note(SharedString::new());
    app.set_size_open(true);
}

/// The settings panel's TOOLBAR list: every tool in the bar's order, shown
/// or not ([105]). Set only when it changes, so a drag along it isn't cut
/// short by the list being remade.
fn show_toolbar(app: &App, toolbar: &Toolbar) {
    let rows: Vec<ToolbarRow> = toolbar
        .order()
        .iter()
        .map(|&slot| ToolbarRow { name: slot.name().into(), key: slot.key().into(), shown: toolbar.is_shown(slot) })
        .collect();
    app.set_toolbar_rows(ModelRc::new(VecModel::from(rows)));
}

fn blend_name(blend: Blend) -> &'static str {
    match blend {
        Blend::Normal => "normal",
        Blend::Multiply => "multiply",
        Blend::Screen => "screen",
        Blend::Darken => "darken",
        Blend::Lighten => "lighten",
    }
}

/// Import: draws a picture from the input folder at random, then loads it.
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
                show(app, &mut s);
                return;
            }
            Err(e) => {
                s.status = e;
                show(app, &mut s);
                return;
            }
        }
    };
    show(app, &mut studio.borrow_mut());
    load(app, studio, drawn);
}

/// Open image…: asks Files' picker for a picture, then loads it.
fn open_image(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let mut s = studio.borrow_mut();
        if s.importing {
            return;
        }
        s.importing = true;
        show(app, &mut s);
    }
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let picked = zyme_app::pick_file("Open an image", "Images", &OPENS).await;
        let Some(app) = app.upgrade() else { return };
        match picked {
            Some(path) => {
                // A piece chosen goes to the top of Open recent ([484]).
                remember_opened(&app, &mut studio.borrow_mut(), &path);
                load(&app, &studio, chosen(path));
            }
            None => {
                let mut s = studio.borrow_mut();
                s.importing = false;
                show(&app, &mut s);
            }
        }
    });
}

/// The Brushes menu ([185]): shown for the tools that take a tip, Round
/// and the installed brushes, which one the tool in hand has (Softness
/// greyed with a mask tip: the mask has its own falloff), and its spacing,
/// flow and dynamics ([286]).
fn show_tips(app: &App, studio: &Studio) {
    let tool = studio.canvas.tool();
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

/// The Brushes menu's callbacks ([185]).
fn wire_brushes(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        // The Brushes menu ([185]): read again each time it opens.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_tips_opened(move || {
            let Some(app) = weak.upgrade() else { return };
            read_brushes(&app, &studio);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_tip_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(index) = usize::try_from(index) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_tip(index) {
                show(&app, &mut s);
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
            show(&app, &mut s);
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
                show(&app, &mut s);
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
        show(&app, &mut s);
    });
}

/// Reads and scales a picture on a thread of its own (a `.zyme` piece
/// flattened), and drops it in as the top layer.
fn load(app: &App, studio: &Rc<RefCell<Studio>>, from: Drawn) {
    if studio.borrow().opens_whole(&from.path) {
        return open_piece(app, studio, from);
    }
    let (send, receive) = oneshot::channel();
    let path = from.path.clone();
    // Fitted to the canvas as it is now.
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
        if s.land(&from, read) {
            show_camera(&app, &mut s.canvas);
        }
        redraw(&app, &mut s.canvas);
        show(&app, &mut s);
    });
}

/// Reads a `.zyme` piece whole on a thread of its own, and opens it as the
/// piece (`Studio::open_piece`, [133]).
fn open_piece(app: &App, studio: &Rc<RefCell<Studio>>, from: Drawn) {
    let (send, receive) = oneshot::channel();
    let path = from.path.clone();
    std::thread::spawn(move || {
        let _ = send.send(piece::open(&path));
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let read = receive.await.unwrap_or_else(|_| Err("the reader stopped".to_owned()));
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        if s.open_piece(&from, read) {
            show_camera(&app, &mut s.canvas);
        }
        redraw(&app, &mut s.canvas);
        show(&app, &mut s);
    });
}

/// Edit ▸ Paste and the canvas's Paste are on when there's something to
/// paste: Z's own layers, or pictures copied in Files ([250]).
fn show_paste(app: &App, studio: &Studio) {
    app.set_can_paste(!studio.clipboard.is_empty() || studio.files_pastable);
}

/// `path` is a `.zyme` piece some of whose layers are scaled, turned or
/// flipped ([123], a Viz board): Z keeps pixels only, so opening it bakes
/// that in, and says so.
fn transformed(path: &Path) -> bool {
    zyme_format::is_bundle(path) && zyme_format::load_manifest(path).is_ok_and(|manifest| manifest.transformed())
}

/// Files dropped on the canvas at the view's point (`x`, `y`) ([116]):
/// read and fitted on a thread of their own, as Import reads a picture,
/// then landed as new layers where they were let go (the point is turned
/// into canvas pixels now, through the camera as it is at the drop).
fn drop_files(app: &App, studio: &Rc<RefCell<Studio>>, x: f32, y: f32, paths: Vec<PathBuf>) {
    let at = studio.borrow().canvas.drop_point(x, y);
    land_files(app, studio, paths, at, "dropped");
}

/// Files dropped or pasted (`what`, [250]) read and fitted on a thread of
/// their own, then landed at canvas point `at` as new layers.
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
        show(&app, &mut s);
        show_camera(&app, &mut s.canvas);
    });
}

/// Dragging out of Z ([117]): a lift from the view (its press is
/// `pressed`'s) or a layer row, offered as files while pressed and written
/// by the time the drag starts. While one is out the view takes no drops,
/// so Z's own PNG let go on its canvas lands as nothing.
fn wire_drags(app: &App, studio: &Rc<RefCell<Studio>>) {
    let state = app.global::<CanvasState>();
    state.set_drag_data(drag::mark());
    app.set_layer_drag_data(drag::mark());
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        let began = move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            app.global::<CanvasState>().set_takes_drops(false);
            s.drag_began();
            show(&app, &mut s);
        };
        state.on_drag_began(began.clone());
        app.on_layer_drag_began(began);
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        let ended = move |left: bool| {
            let Some(app) = weak.upgrade() else { return };
            let state = app.global::<CanvasState>();
            studio.borrow_mut().outbox.ended(left);
            state.set_takes_drops(true);
            state.set_drag_data(drag::mark());
            app.set_layer_drag_data(drag::mark());
        };
        state.on_drag_ended(ended.clone());
        app.on_layer_drag_ended(ended);
    }
    {
        // A layer row pressed: what its drag would carry. Nothing is shown,
        // so the rows aren't touched under the press.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_layer_pressed(move |row| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(row) = usize::try_from(row) else { return };
            let paths = studio.borrow_mut().offer_row(row);
            app.set_layer_drag_data(drag::carrying(paths));
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_layer_released(move || {
            let Some(app) = weak.upgrade() else { return };
            studio.borrow_mut().outbox.withdraw();
            app.set_layer_drag_data(drag::mark());
        });
    }
}

/// Export as PNG, or Export layer as PNG (`layer`): a layer's part is cut
/// on the UI thread (a few milliseconds), the piece copied there; the
/// flattening, encoding and writing happen on a thread of their own.
fn export_png(app: &App, studio: &Rc<RefCell<Studio>>, layer: bool) {
    if !layer && studio.borrow().canvas.piece.doc.has_guides() {
        export_sheet(app, studio);
        return;
    }
    let job = {
        let mut s = studio.borrow_mut();
        let stamp = zyme_io::stamp_now();
        let job = if layer { s.export_layer(stamp) } else { s.export(stamp) };
        show(app, &mut s);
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
        show(&app, &mut s);
    });
}

/// Export as PNG of a Custom theme's sheet ([482]): the save dialog
/// offers `~/Themes/<name>.png` (made if it's missing), and the piece,
/// without its guides, is flattened and written on a thread of its own.
fn export_sheet(app: &App, studio: &Rc<RefCell<Studio>>) {
    let target = {
        let mut s = studio.borrow_mut();
        let target = s.export_sheet();
        show(app, &mut s);
        let Some(target) = target else { return };
        target
    };
    let (doc, suggested) = target;
    if let Some(folder) = suggested.parent()
        && let Err(err) = std::fs::create_dir_all(folder)
    {
        eprintln!("zyme-z: can't make {}: {err}", folder.display());
    }
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::save_file("Export theme", &suggested).await;
        let result = match chosen {
            None => None,
            Some(path) => {
                let (send, receive) = oneshot::channel();
                std::thread::spawn(move || {
                    let written = export::encode(&zyme_format::flatten(&doc))
                        .and_then(|png| zyme_io::write_whole(&path, &png).map_err(|e| e.to_string()))
                        .map(|()| path);
                    let _ = send.send(written);
                });
                Some(receive.await.unwrap_or_else(|_| Err("the writer stopped".to_owned())))
            }
        };
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        match result {
            Some(result) => s.exported(result),
            None => s.sheet_not_exported(),
        }
        show(&app, &mut s);
    });
}

/// Cut out subject: the layer is copied on the UI thread, and the model
/// runs on a thread of its own. Its download line, if it has to fetch its
/// weights, and then its result come back to the status line and the
/// selection; the window carries on meanwhile.
fn cut_out(app: &App, studio: &Rc<RefCell<Studio>>) {
    let job = {
        let mut s = studio.borrow_mut();
        let job = s.cut_out();
        show(app, &mut s);
        let Some(job) = job else { return };
        job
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
            show(&app, &mut s);
        }
        let done = receive.await.unwrap_or_else(|_| subject::Done {
            id,
            canvas: (0, 0),
            result: Err("the cutter stopped".to_owned()),
        });
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        if s.cut_done(done) {
            redraw(&app, &mut s.canvas);
        }
        show(&app, &mut s);
    });
}

/// Deeper ([469]): the frame lifted and the document copied on the UI
/// thread, flattened, cropped and upscaled on a thread of its own; its
/// answer comes back to the piece, unless Esc cancelled it. The model's
/// run can't be stopped part way: a cancelled one finishes unseen.
fn deepen(app: &App, studio: &Rc<RefCell<Studio>>) {
    let job = {
        let mut s = studio.borrow_mut();
        let job = s.deeper_commit();
        show(app, &mut s);
        let Some(job) = job else { return };
        job
    };
    let id = job.id;
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(job.run());
    });
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let done = receive.await;
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        match done {
            Ok(done) => {
                if s.deeper_done(done) {
                    redraw(&app, &mut s.canvas);
                }
            }
            Err(_) => s.deeper_stopped(id),
        }
        show(&app, &mut s);
    });
}

/// What's left for the window after a key or a menu item: a picture to
/// read, a dialog, a sheet or panel to open or close. Runs with the studio
/// free, since most of these borrow it again.
fn follow(app: &App, studio: &Rc<RefCell<Studio>>, then: Then) {
    match then {
        Then::Import => import(app, studio),
        Then::Open => open_image(app, studio),
        Then::Save(ask) => save(app, studio, ask),
        Then::Export(layer) => export_png(app, studio, layer),
        Then::CutOut => cut_out(app, studio),
        Then::Deepen => deepen(app, studio),
        Then::Sheet(open) => app.set_keys_open(open),
        Then::SizeSheet(true) => open_size_sheet(app, &studio.borrow(), true),
        Then::SizeSheet(false) => app.invoke_close_size_sheet(),
        Then::New => open_size_sheet(app, &studio.borrow(), false),
        Then::FeatherSheet(open) => {
            if open {
                app.set_feather(studio.borrow().canvas.feather);
                app.set_feather_open(true);
            } else {
                app.invoke_close_feather_sheet();
            }
        }
        Then::FocusAdjust => {
            show(app, &mut studio.borrow_mut());
            app.invoke_focus_adjust();
        }
        Then::Rename(row) => app.set_renaming(i32::try_from(row).unwrap_or(-1)),
        Then::Paste(paths, at) => land_files(app, studio, paths, at, "pasted"),
        Then::Settings => app.set_settings_open(!app.get_settings_open()),
        Then::CloseSettings => app.set_settings_open(false),
        Then::MenuBar => app.invoke_open_menus(),
        Then::CancelDrag => {
            app.set_drag_row(-1);
            app.set_tool_drag_row(-1);
        }
        Then::OpenRecent(path) => open_recent(app, studio, path),
        Then::ShowRecent => {
            let mut s = studio.borrow_mut();
            show_recent(app, &mut s);
            show(app, &mut s);
        }
        Then::Show | Then::Nothing => {}
    }
}

/// File ▸ Open recent's piece ([484]): loaded as Open image… loads one,
/// and to the top of the list.
fn open_recent(app: &App, studio: &Rc<RefCell<Studio>>, path: PathBuf) {
    {
        let mut s = studio.borrow_mut();
        if s.importing {
            return;
        }
        s.importing = true;
        remember_opened(app, &mut s, &path);
        show(app, &mut s);
    }
    load(app, studio, chosen(path));
}

/// The menus ([121]): every item of the menu bar and the right-click
/// menus, and the options bar's selection buttons, by id through
/// `Studio::menu`; the feather sheet's Feather; and the Adjust section's
/// values and release, and a row's `adj` badge.
/// The tool bar: a tool's tile, and the Select slot and the options bar's
/// dropdown of its kinds ([166]), which pick one by its `select::Member::id`;
/// and a tile's right-click ▸ Show documentation ([265]), Docs at its entry.
fn wire_tools(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_show_docs(move |entry| {
            let Err(e) = zyme_app::docs::show(&entry) else { return };
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.status = format!("Couldn't open Docs: {e}");
            show(&app, &mut s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_tool_chosen(move |index| {
            let (Some(app), Some(tool)) = (weak.upgrade(), tools::from_index(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_tool(tool) {
                show(&app, &mut s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_select_chosen(move |id| {
            let (Some(app), Some(member)) = (weak.upgrade(), Member::from_id(&id)) else { return };
            let mut s = studio.borrow_mut();
            if s.pick(member) {
                redraw(&app, &mut s.canvas);
                show(&app, &mut s);
            }
        });
    }
}

/// Closing the window (its close button, or the session's Power off and
/// Restart asking every window to close, `core/shell.md`): a saved piece
/// just closes; an unsaved one keeps the window and opens the close sheet,
/// whose Save closes once the piece is written and Don't save closes.
fn wire_closing(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.window().on_close_requested(move || {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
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
            save_then(&app, &studio, false, |_| close_now());
        });
    }
    app.on_closing_discard(close_now);
}

/// Ends Z: its one window's `run` returns.
fn close_now() {
    if let Err(e) = slint::quit_event_loop() {
        eprintln!("zyme-z: couldn't close: {e}");
    }
}

fn wire_menus(app: &App, studio: &Rc<RefCell<Studio>>) {
    {
        // A menu opening drops the gone pieces from Open recent ([484]).
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_recent_check(move || {
            let Some(app) = weak.upgrade() else { return };
            show_recent(&app, &mut studio.borrow_mut());
        });
    }
    {
        // A menu opening reads the file clipboard again ([250]).
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_paste_check(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.paste_check();
            show_paste(&app, &s);
        });
    }
    {
        let studio = Rc::clone(studio);
        app.on_canvas_pointed(move |x, y| studio.borrow_mut().menu_point = (x, y));
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_adjust_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            // An adjustment layer's settings ([140]), or a layer's own five.
            let changed = if s.canvas.effect().is_some() {
                s.preview_effect([app.get_effect_a(), app.get_effect_b(), app.get_effect_c()])
            } else {
                s.preview_adjust(Adjust {
                    hue: app.get_adjust_hue(),
                    saturation: app.get_adjust_saturation(),
                    lightness: app.get_adjust_lightness(),
                    brightness: app.get_adjust_brightness(),
                    contrast: app.get_adjust_contrast(),
                })
            };
            if changed {
                redraw(&app, &mut s.canvas);
            }
        });
    }
    {
        // Exact on release: the rows' thumbnails and badges catch up.
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_adjust_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.settle_adjust();
            // An adjustment layer's effect, drawn cheaply while it moved,
            // is drawn exactly now ([133]).
            if s.canvas.effect().is_some() {
                redraw(&app, &mut s.canvas);
            }
            show(&app, &mut s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_layer_renamed(move |row, name| {
            let (Some(app), Ok(row)) = (weak.upgrade(), usize::try_from(row)) else { return };
            let mut s = studio.borrow_mut();
            s.rename_row(row, &name);
            show(&app, &mut s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_adjust_badge(move |row| {
            let (Some(app), Ok(row)) = (weak.upgrade(), usize::try_from(row)) else { return };
            let then = {
                let mut s = studio.borrow_mut();
                let then = s.adjust_badge(row);
                show(&app, &mut s);
                then
            };
            follow(&app, &studio, then);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(studio));
        app.on_menu_chosen(move |id| {
            let Some(app) = weak.upgrade() else { return };
            let then = {
                let mut s = studio.borrow_mut();
                let then = s.menu(&id);
                s.settle();
                // Whatever it did, or why it couldn't, shows.
                redraw(&app, &mut s.canvas);
                show(&app, &mut s);
                show_camera(&app, &mut s.canvas);
                show_size(&app, &s.canvas);
                then
            };
            follow(&app, &studio, then);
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
            show(&app, &mut s);
        });
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // `--bench` plays scripted gestures and prints their frame times
    // (`perf`); with no display it draws offscreen, chosen before Qt starts.
    let bench = std::env::args().skip(1).any(|arg| arg == perf::FLAG).then(perf::Screen::choose);
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    // `ZYME_PERF=1`: a row of timings per frame (`core/performance.md`).
    perf::open_log();
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let state = app.global::<CanvasState>();
    app.set_mod_name(zyme_canvas::keys::MOD.into());
    let rows: Vec<KeyRow> =
        keys::sheet().into_iter().map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() }).collect();
    app.set_key_rows(ModelRc::new(VecModel::from(rows)));
    let presets: Vec<SizePreset> = size::PRESETS.iter().map(|&(name, size)| size_row(name, size)).collect();
    app.set_presets(ModelRc::new(VecModel::from(presets)));
    // Joining adds Z's entry at the defaults the first time, and makes its
    // folders.
    // The benchmark leaves the folders and Z's settings alone.
    let (io, error) = match bench.map_or_else(Config::open, |_| None) {
        Some(config) => {
            let (io, error) = config.join(SLUG, true);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None if bench.is_some() => (None, None),
        None => (None, Some("No home folder: nothing to import.".to_owned())),
    };
    // The sizes New made lately, shared with Promise in canvas.json beside
    // io.json ([248]).
    let sizes = Remembered::open(io.as_ref().and_then(|io| Remembered::shared(io.config().file())));
    // So is the tool bar's arrangement ([105]).
    let toolbar = Toolbar::open(io.as_ref().and_then(|io| settings::beside(io.config().file(), SLUG)));
    // And each brush's tip, spacing, flow and dynamics ([185], [286]).
    let brushes =
        brushes::Brushes::open(io.as_ref().and_then(|io| settings::beside(io.config().file(), SLUG)), &brushes::TOOLS);
    let studio = Rc::new(RefCell::new(Studio { toolbar, brushes, ..Studio::new(io, sizes) }));
    app.set_feather(studio.borrow().canvas.feather);
    if let Some(e) = error {
        eprintln!("zyme-z: {e}");
        studio.borrow_mut().status = e;
    }
    {
        let mut s = studio.borrow_mut();
        // And Clip to canvas, app-wide ([150]).
        recall_clip(&mut s);
        show_recent(&app, &mut s);
        redraw(&app, &mut s.canvas);
        show(&app, &mut s);
        show_toolbar(&app, &s.toolbar);
        show_camera(&app, &mut s.canvas);
    }

    wire_tools(&app, &studio);
    wire_brushes(&app, &studio);
    // The brushes the tools' tips are kept by ([185]); the benchmark
    // brings its own.
    if bench.is_none() {
        read_brushes(&app, &studio);
    }
    wire_closing(&app, &studio);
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
                    dragging: app.get_drag_row() >= 0 || app.get_tool_drag_row() >= 0,
                    feather_sheet: app.get_feather_open(),
                    ..s.context(app.get_keys_open(), app.get_size_open(), app.get_settings_open())
                };
                let Some(action) = keys::dispatch(&press, context) else {
                    return false;
                };
                let then = s.key(action);
                // Esc may have ended a press a cut-out was waiting on.
                let settled = s.settle();
                if then == Then::Show || settled {
                    // `0` may have moved the view under a warp being dragged.
                    if s.canvas.view_moved() {
                        ask_frame(weak.clone(), Rc::clone(&studio));
                    }
                    redraw(&app, &mut s.canvas);
                    show(&app, &mut s);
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
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_settings_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let size = app.global::<CanvasState>().get_size();
            // The Brush's slider is Hardness ([153]).
            let brush = s.canvas.tool() == Kind::Brush;
            let settings = s.canvas.settings_mut();
            settings.size = size;
            settings.softness = if brush { 1.0 - app.get_hardness() } else { app.get_softness() };
            settings.strength = app.get_strength();
            settings.radius = app.get_radius();
            read_brush(&app, settings);
            s.canvas.feather = app.get_feather();
            if let Some(finish) = s.finish() {
                *finish = Finish { feather: app.get_edge_feather(), anti_alias: app.get_anti_alias() };
            }
            if let Some(tolerance) = s.tolerance() {
                *tolerance = app.get_tolerance().round().clamp(0.0, 255.0) as u8;
            }
            if s.canvas.tool() == Kind::Wand {
                s.canvas.wand.contiguous = app.get_contiguous();
            }
            if s.canvas.tool() == Kind::Lasso {
                let magnet = &mut s.canvas.lasso.magnet;
                magnet.width = app.get_magnet_width().round().clamp(1.0, 40.0);
                magnet.contrast = app.get_contrast().round().clamp(1.0, 100.0) as u8;
            }
            s.threshold = app.get_threshold().round().clamp(0.0, 255.0);
            s.softness = app.get_shape_softness().round().clamp(0.0, 255.0);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        state.on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            // What the view's drag carries out, if the press goes past 8px:
            // a lift's files, else nothing, so the drag lets go of the
            // canvas's own press ([117]).
            let state = app.global::<CanvasState>();
            let started = zyme_canvas::perf::start();
            let down = s.pointer_down(x, y, control);
            zyme_canvas::perf::add(zyme_canvas::perf::Phase::Stamp, started);
            match down {
                Down::Lifted(paths, image) => {
                    state.set_drag_image(image);
                    state.set_drag_data(drag::carrying(paths));
                }
                Down::Canvas | Down::Nothing => state.set_drag_data(DataTransfer::default()),
            }
            redraw(&app, &mut s.canvas);
            show(&app, &mut s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
            zyme_canvas::perf::frame(|| format!("press {}", s.canvas.doing()));
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        state.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            // A lift let go before it was dragged: its file goes.
            s.outbox.withdraw();
            app.global::<CanvasState>().set_drag_data(drag::mark());
            let doing = zyme_canvas::perf::on().then(|| s.canvas.doing());
            let started = zyme_canvas::perf::start();
            s.canvas.pointer_up();
            s.settle();
            zyme_canvas::perf::add(zyme_canvas::perf::Phase::Stamp, started);
            redraw(&app, &mut s.canvas);
            show(&app, &mut s);
            show_camera(&app, &mut s.canvas);
            show_size(&app, &s.canvas);
            zyme_canvas::perf::frame(|| format!("release {}", doing.unwrap_or_default()));
        });
    }
    {
        // Move's double-click picks the layer under it ([129]).
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        state.on_double_clicked(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.canvas.double_click(x, y) {
                // The view of a mask ends when another layer is current.
                redraw(&app, &mut s.canvas);
                show(&app, &mut s);
            }
        });
    }
    // The view's own callbacks (a drag's move, zoom, its size, the
    // navigation keys going up, focus loss) and Shift and Alt held.
    wire_canvas(&app, &studio);
    // Pictures dragged in from Files, the desktop or another program land
    // on the canvas as new layers ([116]); `wire_canvas` says whether a
    // drag carries files.
    state.set_takes_drops(true);
    // Dragging out of Z: a lift from the view, or a layer row ([117]).
    wire_drags(&app, &studio);
    // The menus, and the options bar's selection buttons ([121]).
    wire_menus(&app, &studio);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        state.on_files_dropped(move |x, y, data| {
            let Some(app) = weak.upgrade() else { return };
            let paths: Vec<PathBuf> =
                data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
            if !paths.is_empty() {
                drop_files(&app, &studio, x, y, paths);
            }
        });
    }
    {
        // The Shape tool's picker.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_shape_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(index) = usize::try_from(index) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_shape(index) {
                redraw(&app, &mut s.canvas);
                show(&app, &mut s);
            }
        });
    }
    {
        // Shape from layer alpha, brightness or selection, in
        // `shapes::Source::ALL`'s order.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_shape_from(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&source) = usize::try_from(index).ok().and_then(|i| shapes::Source::ALL.get(i)) else { return };
            let mut s = studio.borrow_mut();
            s.shape_from(source);
            redraw(&app, &mut s.canvas);
            show(&app, &mut s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_chosen(move |row, command| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(row) = usize::try_from(row) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_row(row, command) {
                // The view of a mask ends when another layer is current.
                redraw(&app, &mut s.canvas);
            }
            show(&app, &mut s);
        });
    }
    {
        // A row's eye.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_visibility_toggled(move |row| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(row) = usize::try_from(row) else { return };
            let mut s = studio.borrow_mut();
            if s.toggle_row(row) {
                redraw(&app, &mut s.canvas);
            }
            show(&app, &mut s);
        });
    }
    {
        // The opacity slider: live while it's dragged, one undo step when
        // it's let go.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_opacity_changed(move |value| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if !s.canvas.pressing() && s.canvas.piece.adjust_opacity(value / 100.0) {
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
            show(&app, &mut s);
        });
    }
    {
        // A layer row dragged up or down the list and dropped.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_moved(move |from, to| {
            let Some(app) = weak.upgrade() else { return };
            let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) else { return };
            let mut s = studio.borrow_mut();
            if s.move_row(from, to) {
                redraw(&app, &mut s.canvas);
            }
            show(&app, &mut s);
        });
    }
    {
        // A layer row's thumbnail: its pixels or its mask targeted.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_thumb_chosen(move |row, mask, command| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(row) = usize::try_from(row) else { return };
            let mut s = studio.borrow_mut();
            if s.thumb(row, mask, command) {
                redraw(&app, &mut s.canvas);
            }
            show(&app, &mut s);
        });
    }
    {
        // The selection tools' mode: New, Add, Subtract, Intersect.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_combine_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(index) = usize::try_from(index) else { return };
            let mut s = studio.borrow_mut();
            if s.choose_combine(index) {
                show(&app, &mut s);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        // The options bar's swatches: a click swaps them, as X does ([153]).
        app.on_greys_swapped(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.greys = s.canvas.greys.swapped();
            show(&app, &mut s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_blend_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&blend) = usize::try_from(index).ok().and_then(|i| BLENDS.get(i)) else { return };
            let mut s = studio.borrow_mut();
            s.canvas.piece.set_blend(blend);
            redraw(&app, &mut s.canvas);
            show(&app, &mut s);
        });
    }
    {
        // The size sheet's Make or Resize: true when it took the size, and
        // the sheet closes; false keeps it open with what's wrong.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_size_accepted(move |width, height, anchor| {
            let Some(app) = weak.upgrade() else { return false };
            let size = match size::parse(&width, &height) {
                Ok(size) => size,
                Err(e) => {
                    app.set_size_note(e.into());
                    return false;
                }
            };
            let mut s = studio.borrow_mut();
            if app.get_size_anchored() {
                let anchor = usize::try_from(anchor).ok().and_then(Anchor::from_index).unwrap_or_default();
                s.canvas_size(size, anchor);
            } else {
                s.make_new(size);
            }
            redraw(&app, &mut s.canvas);
            show(&app, &mut s);
            show_camera(&app, &mut s.canvas);
            true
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

    {
        // The settings panel's TOOLBAR list ([105]): an eye, a drag, Reset.
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_toolbar_toggled(move |row| {
            let (Some(app), Ok(row)) = (weak.upgrade(), usize::try_from(row)) else { return };
            let mut s = studio.borrow_mut();
            if s.toggle_tool_row(row) {
                show(&app, &mut s);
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
                show(&app, &mut s);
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
            show(&app, &mut s);
            show_toolbar(&app, &s.toolbar);
        });
    }

    // A change made elsewhere (Files' menus or following a rename, another
    // Z) shows within a second. One stat a second when nothing changed.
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
                show_paste(&app, &s);
            }
        });
    }

    // `zyme-z PICTURE`: how the desktop and Files open a `.zyme` (#320,
    // the session's `zyme-mimeapps.list`), as Open image… would onto the
    // empty canvas, so a piece opens whole. Each opens its own process and
    // window. Not while benchmarking.
    if bench.is_none()
        && let Some(path) = named_picture(std::env::args_os().skip(1))
    {
        let path = std::path::absolute(&path).unwrap_or(path);
        {
            let mut s = studio.borrow_mut();
            s.importing = true;
            remember_opened(&app, &mut s, &path);
        }
        load(&app, &studio, chosen(path));
    }

    let Some(screen) = bench else { return app.run() };
    let bench = perf::start(&app, &studio, screen);
    app.run()?;
    bench.report(&app);
    Ok(())
}

#[cfg(test)]
mod tests;
