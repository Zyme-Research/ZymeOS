//! The round's tools ([290]): the three toolsets a host chooses between,
//! each a different amount of `zyme-canvas`, with no Slint here so what a
//! mode has, and hasn't, is tested without a display.
//!
//! - **Full** is Z's canvas: every kind of gesture, undo, Move's turn,
//!   distort and pick, masks, adjustment layers, Mirror, the selection's
//!   commands and the layer stack's.
//! - **Promise** is Promise's canvas: no undo, no kept poses, brushes
//!   confined to the selection, a picture in hand over a ground. A picture
//!   placed commits the one before; Enter commits, Delete throws away, Cut
//!   lifts into hand, ADJUST bakes at the release, and Blur, Dust and
//!   Hue/Saturation are applied to the ground once.
//! - **Minimal** is the building of [279] (Move, Erase, the layer order,
//!   delete, undo, redo) with Blur, Smieer, a Select of three kinds that
//!   cuts and deletes, and Adjust.
//!
//! A mode's canvas is built with that mode's tools and switches
//! ([`canvas`]), so the canvas itself refuses a tool the mode hasn't; every
//! command goes through [`Game::command`] by its id and is refused by
//! [`has`] outside the mode's own, and a dial through [`Game::dial`], which
//! takes only the dials the mode shows. The window is Z's ([556]): its tool
//! bar, options bar, menus and right panel, filled with what
//! [`Game::tool_buttons`], [`Game::options`], [`Game::layer_dials`] and
//! [`Game::menus`] say, so a mode's screen is its tool set and nothing else.
//! The tools' names and keys, the bar's lines, the adjustment layers'
//! settings and LAYERS' rows are Z's own (`zyme_canvas::{tools, hints,
//! effects, layers}`); the menus are Z's words in Z's order, which a test
//! holds against Z's window.
//!
//! Nothing here opens, imports, pastes, saves or exports: the five dealt
//! pictures are the only way in ([`Game::land`]) and the hand-in the only
//! way out, in every mode. Brush tips and the `.zb` shape library stay out
//! too: they're files on a player's own machine, and a round's material is
//! the same for everyone.

use std::sync::Arc;

use image::RgbaImage;
use zyme_canvas::keys::MOD;
use zyme_canvas::rect::Rect;
use zyme_canvas::select::{self, Member};
use zyme_canvas::{
    Arrange, Axis, Canvas, Cap, Combine, Flip, Greys, Ground, Kind, MaskOp, Merge, Pressed, Primitive, SelectKey,
    Settings, Stencil, Unlimited, selection,
};
use zyme_canvas::{effects, hints, layers, tools};
use zyme_format::{Adjust, Effect, Layer};
use zyme_impress::wire::{Shape, Toolset};

use crate::game::Game;

/// The ground's name in Promise's toolset: everything committed, one layer.
pub const GROUND: &str = "Ground";

const PROMISE: [Kind; 11] = [
    Kind::Move,
    Kind::Blur,
    Kind::Noise,
    Kind::Erase,
    Kind::Smudge,
    Kind::Warp,
    Kind::Marquee,
    Kind::Lasso,
    Kind::Quick,
    Kind::Wand,
    Kind::Shape,
];
const MINIMAL: [Kind; 6] = [Kind::Move, Kind::Erase, Kind::Blur, Kind::Smudge, Kind::Marquee, Kind::Lasso];

/// The canvas's tools in `toolset`, Move in hand first: Z's twelve kinds,
/// Promise's (no mask Brush: it has no masks), or Minimal's.
pub fn kinds(toolset: Toolset) -> &'static [Kind] {
    match toolset {
        Toolset::Full => &Kind::ALL,
        Toolset::Promise => &PROMISE,
        Toolset::Minimal => &MINIMAL,
    }
}

/// Select's kinds in `toolset`: Z's seven, or Minimal's three (the two
/// marquees and the freehand lasso, the ones that need no explaining).
pub fn members(toolset: Toolset) -> &'static [Member] {
    match toolset {
        Toolset::Full | Toolset::Promise => &select::MEMBERS,
        Toolset::Minimal => &[Member::Rectangle, Member::Ellipse, Member::Lasso],
    }
}

/// The canvas a round in `toolset` is built on, one size for everyone in
/// the round's `shape` ([508]), with the switches of the app the mode is
/// named for.
pub fn canvas(toolset: Toolset, shape: Shape) -> Canvas<Kind> {
    let (width, height) = shape.size();
    // Rounds keep the white the canvas showed before [485].
    let fresh = Canvas::new(kinds(toolset), Unlimited, (width, height)).on_ground(Ground::White);
    let mut canvas = match toolset {
        // Promise's: no undo, and no pose or lattice kept, so every
        // transform resamples what's there.
        Toolset::Promise => fresh.keeping_poses(false),
        Toolset::Full | Toolset::Minimal => fresh.with_undo(Cap::DEFAULT),
    };
    match toolset {
        Toolset::Full => {
            canvas.transforms = true;
            canvas.adjustments = true;
        }
        Toolset::Minimal => {
            canvas.transforms = true;
        }
        Toolset::Promise => {
            // With a selection the brushes reach only inside it; Move's
            // turn and distort follow the picture in hand (`Game::press`).
            canvas.confined = true;
            // Nothing in hand yet, and the ground is never moved.
            canvas.handles = false;
            canvas.piece.doc.layers.push(Layer::new(GROUND, RgbaImage::new(width, height)));
            canvas.piece.choose(0);
        }
    }
    if kinds(toolset).contains(&Kind::Shape) {
        canvas.choose_stencil(Arc::new(Stencil::primitive(Primitive::ALL[0])));
    }
    canvas
}

/// The mode has the command `id`: the one place that says what each
/// toolset can be asked to do. A tool's or a Select kind's own id is also
/// checked against the mode's lists when it's taken up.
pub fn has(toolset: Toolset, id: &str) -> bool {
    const MINIMAL_COMMANDS: [&str; 11] = [
        "edit.undo",
        "edit.redo",
        "layer.up",
        "layer.down",
        "layer.top",
        "layer.bottom",
        "layer.delete",
        "layer.hsl",
        "select.all",
        "select.deselect",
        "select.delete",
    ];
    const PROMISE_COMMANDS: [&str; 11] = [
        "select.all",
        "select.deselect",
        "select.reselect",
        "select.invert",
        "select.feather",
        "select.delete",
        "select.anti-alias",
        "select.contiguous",
        "layer.flip-h",
        "layer.flip-v",
        "adjust.back-out",
    ];
    let tool = id.starts_with("tool.") || id.starts_with("select.kind.");
    match toolset {
        Toolset::Full => !id.starts_with("hand.") && !id.starts_with("effect.") && id != "adjust.back-out",
        Toolset::Promise => {
            tool || PROMISE_COMMANDS.contains(&id)
                || id == "select.cut"
                || ["hand.", "effect.", "combine.", "shape.", "layer.blend."].iter().any(|group| id.starts_with(group))
        }
        Toolset::Minimal => tool || MINIMAL_COMMANDS.contains(&id) || id == "select.cut",
    }
}

/// A tool's name on the bar, Z's (`zyme_canvas::tools`), Select's kinds as
/// the one tool they are there. Only what's shown: the commands
/// ([`tool_id`]) keep `warp`, `smudge` and `noise`.
pub fn name(tool: Kind) -> &'static str {
    if select::holds(tool) { "Select" } else { tools::name(tool) }
}

/// The command that takes `tool` up: Select's kinds share one.
pub fn tool_id(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "tool.move",
        Kind::Blur => "tool.blur",
        Kind::Noise => "tool.noise",
        Kind::Erase => "tool.erase",
        Kind::Brush => "tool.brush",
        Kind::Smudge => "tool.smudge",
        Kind::Warp => "tool.warp",
        Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand => "tool.select",
        Kind::Shape => "tool.shape",
    }
}

/// Select's modes, in the options bar's order: New, Add, Subtract,
/// Intersect.
const COMBINES: [Combine; 4] = [Combine::Replace, Combine::Add, Combine::Subtract, Combine::Intersect];

/// The Shape tool's shapes: the canvas's seven primitives, by its picker's
/// order (`Primitive::ALL`). No `.zb` library: that's a player's own files.
const SHAPES: [&str; 7] = ["Circle", "Rectangle", "Rounded rectangle", "Triangle", "Star", "Ring", "Hexagon"];

/// A new effect of the kind `id` (`adjustment.…`, `effect.…`), as Z's and
/// Promise's start.
fn fresh_effect(id: &str) -> Option<Effect> {
    let fresh = match id {
        "blur" => effects::Fresh::Blur,
        "noise" => effects::Fresh::Noise,
        "hsv" => effects::Fresh::Hsv,
        _ => return None,
    };
    Some(fresh.effect(fastrand::u32(..)))
}

/// An effect's settings as dials, in Z's ranges: Blur its Radius, Dust
/// its Amount and Size, Hue/Saturation its three.
fn effect_dials(effect: Effect, ids: [&'static str; 3]) -> Vec<Dial> {
    let ([a, b, c], [x, y, z]) = (ids, effects::values(effect));
    match effect {
        Effect::Blur { .. } => vec![Dial::new(a, "Radius", x, 0.0, effects::MOST_RADIUS)],
        Effect::Noise { .. } => {
            vec![Dial::new(a, "Amount", x, 0.0, 100.0), Dial::new(b, "Size", y, 1.0, effects::MOST_SIZE)]
        }
        Effect::Hsv { .. } => vec![
            Dial::new(a, "Hue", x, -180.0, 180.0),
            Dial::new(b, "Saturation", y, -100.0, 100.0),
            Dial::new(c, "Lightness", z, -100.0, 100.0),
        ],
    }
}

/// `effect` with the dial at `place` moved to `value`, its kind and its
/// grain's seed kept.
fn effect_with(effect: Effect, place: usize, value: f32) -> Effect {
    let mut values = effects::values(effect);
    if let Some(slot) = values.get_mut(place) {
        *slot = value;
    }
    effects::with_values(effect, values)
}

/// The five rows of Adjust, Z's and Promise's: (dial, name, limit).
const ADJUST: [(&str, &str, f32); 5] = [
    ("adjust.hue", "Hue", 180.0),
    ("adjust.saturation", "Saturation", 100.0),
    ("adjust.lightness", "Lightness", 100.0),
    ("adjust.brightness", "Brightness", 100.0),
    ("adjust.contrast", "Contrast", 100.0),
];

fn adjust_values(adjust: Adjust) -> [f32; 5] {
    [adjust.hue, adjust.saturation, adjust.lightness, adjust.brightness, adjust.contrast]
}

fn adjust_with(adjust: Adjust, place: usize, value: f32) -> Adjust {
    let mut values = adjust_values(adjust);
    if let Some(slot) = values.get_mut(place) {
        *slot = value;
    }
    let [hue, saturation, lightness, brightness, contrast] = values;
    Adjust { hue, saturation, lightness, brightness, contrast }.clamped()
}

/// A tool on the bar: the command that takes it up, its name and key (which
/// picks its Plain icon, `ZIcons.tool`), and its hover name ([`tools::hint`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Button {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub active: bool,
    pub key: &'static str,
    pub name: &'static str,
}

/// What a part of the options bar is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Part {
    /// A button for a command, or (with `choices`) for a list of them.
    #[default]
    Button,
    /// One of Select's modes, an index into [`COMBINES`].
    Combine(usize),
    /// The mask Brush's two greys.
    Greys,
    /// A dial.
    Slider,
    /// The brush settings panel's button: flow and the dynamics.
    Dynamics,
    /// A line saying what the brush does to an adjustment layer.
    Says,
    /// A rule between groups.
    Rule,
}

/// A part of the options bar, in Z's order. `hint` is its hover name; empty
/// for none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Opt {
    pub part: Part,
    pub id: String,
    pub label: String,
    pub hint: String,
    pub active: bool,
    pub enabled: bool,
    pub dial: Option<Dial>,
    pub choices: Vec<Choice>,
}

impl Opt {
    fn new(part: Part) -> Opt {
        Opt { part, enabled: true, ..Opt::default() }
    }

    fn button(id: &str, label: impl Into<String>, hint: impl Into<String>) -> Opt {
        Opt { id: id.to_owned(), label: label.into(), hint: hint.into(), ..Opt::new(Part::Button) }
    }

    fn slider(dial: Dial) -> Opt {
        Opt { id: dial.id.to_owned(), label: dial.label.to_owned(), dial: Some(dial), ..Opt::new(Part::Slider) }
    }
}

/// One line of a button's list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// SVG path commands in a 16 × 16 box, for Select's kinds.
    pub glyph: &'static str,
    pub active: bool,
}

/// A slider: a setting by its id, whole numbers between `min` and `max`.
/// A `jog` is Promise's strip: it holds no value, only a push of up to
/// `max` either way, baked when it's let go. A `share` runs 0–1, shown to
/// two places as Z's Softness and Strength are; `curve` is the track's
/// (`ZSlider`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dial {
    pub id: &'static str,
    pub label: &'static str,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub jog: bool,
    pub share: bool,
    pub curve: f32,
}

impl Dial {
    fn new(id: &'static str, label: &'static str, value: f32, min: f32, max: f32) -> Dial {
        Dial { id, label, value: value.round().clamp(min, max), min, max, jog: false, share: false, curve: 1.0 }
    }

    fn share(id: &'static str, label: &'static str, value: f32, min: f32) -> Dial {
        Dial { value: value.clamp(min, 1.0), share: true, ..Dial::new(id, label, 0.0, min, 1.0) }
    }
}

/// A menu of the building's menu bar.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// A line of a menu: a command, its key as a hint, whether it can be done
/// now, and a tick for a switch that's on. One with a `submenu` opens it
/// and has no id; no label is a rule between groups.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: String,
    pub enabled: bool,
    pub checked: Option<bool>,
    pub submenu: Vec<Item>,
}

impl Item {
    fn new(id: &'static str, label: &'static str, shortcut: &str, enabled: bool) -> Item {
        Item { id, label, shortcut: shortcut.replace("Mod", MOD), enabled, ..Item::default() }
    }

    fn sub(label: &'static str, enabled: bool, submenu: Vec<Item>) -> Item {
        Item { label, enabled, submenu, ..Item::default() }
    }

    fn rule() -> Item {
        Item::default()
    }

    fn is_rule(&self) -> bool {
        self.label.is_empty()
    }
}

/// `items` as `toolset` has them: a command it hasn't goes, with a submenu
/// or a rule left with nothing to hold or part.
fn kept(toolset: Toolset, items: Vec<Item>) -> Vec<Item> {
    let mut kept: Vec<Item> = Vec::new();
    for mut item in items {
        if !item.submenu.is_empty() {
            item.submenu = self::kept(toolset, item.submenu);
            if item.submenu.is_empty() {
                continue;
            }
        } else if !item.is_rule() && !has(toolset, item.id) {
            continue;
        }
        if item.is_rule() && kept.last().is_none_or(Item::is_rule) {
            continue;
        }
        kept.push(item);
    }
    if kept.last().is_some_and(Item::is_rule) {
        kept.pop();
    }
    kept
}

/// What a command asks of the window rather than the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// ADJUST takes the keys (Mod + U).
    Adjust,
    /// The feather sheet, at this radius (Shift + F6).
    Feather(f32),
    /// The row whose name is typed over, from the top.
    Rename(usize),
}

/// Promise's whole-canvas effect, previewed on the ground until Apply.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub effect: Effect,
    /// The ground as the sheet found it.
    held: RgbaImage,
}

/// What a round's tools keep beside the canvas.
pub struct Bench {
    pub toolset: Toolset,
    /// Select's kind last used: Q and its slot take it up.
    member: Member,
    /// The tool the mask Brush was taken up from, to go back to.
    brush_from: Kind,
    /// The Shape tool's primitive, by its place in `SHAPES`.
    shape: usize,
    /// Promise's ADJUST push under way: the layer's pixels as it found
    /// them, when a selection confines it.
    push: Option<Option<RgbaImage>>,
    /// The push was backed out of (Esc): the rest of the drag does nothing.
    backed_out: bool,
    /// Promise's Image sheet, while one is open.
    pub sheet: Option<Sheet>,
}

impl Bench {
    pub fn new(toolset: Toolset) -> Bench {
        let member = members(toolset).first().copied().unwrap_or(select::DEFAULT);
        Bench { toolset, member, brush_from: Kind::Move, shape: 0, push: None, backed_out: false, sheet: None }
    }
}

impl Game {
    /// A fresh canvas for a round in `toolset`, `shape`'s size: that mode's
    /// tools and switches, nothing on it (Promise's: its ground), Move in
    /// hand. The view's size and the keys held are the window's, so they
    /// carry over; the new canvas is fitted to the view whatever its shape
    /// (a portrait one stands as tall as the view, centred across it).
    pub fn set_up(&mut self, toolset: Toolset, shape: Shape) {
        let old = std::mem::replace(&mut self.canvas, canvas(toolset, shape));
        let (width, height) = old.camera.view();
        self.canvas.camera.set_view(width, height);
        self.canvas.shift = old.shift;
        self.canvas.alt = old.alt;
        self.bench = Bench::new(toolset);
    }

    /// Promise's: a picture is in hand, the layer over the ground.
    pub fn in_hand(&self) -> bool {
        self.bench.toolset == Toolset::Promise && self.canvas.piece.doc.layers.len() > 1
    }

    /// Select's kind in hand, if a selection tool is.
    pub fn member(&self) -> Option<Member> {
        Member::of(self.canvas.tool(), self.canvas.marquee.shape, self.canvas.lasso.trace)
    }

    /// The dealt picture at `index` on the canvas, centred, Move in hand:
    /// the one way anything reaches it, in every mode. A layer above the
    /// current one (one undo step); in Promise's toolset the picture in
    /// hand, the one before committed to the ground first.
    pub fn land(&mut self, index: usize) -> bool {
        let Some(layer) = self.building.as_ref().and_then(|b| b.layer_of(index)) else { return false };
        if self.bench.toolset == Toolset::Promise {
            if self.bench.sheet.is_some() {
                self.status = "Apply or Cancel the effect first.".to_owned();
                return false;
            }
            if self.canvas.pressing() {
                self.canvas.pointer_up();
            }
            if self.in_hand() && !self.commit() {
                return false;
            }
        }
        let (width, height) = self.canvas.piece.size();
        let centre = (width as i32 / 2, height as i32 / 2);
        let placed = self.canvas.drop_layers(vec![layer], centre);
        if placed {
            // A picture placed is one to move.
            self.canvas.choose_tool(Kind::Move);
            self.status.clear();
        }
        self.settle();
        placed
    }

    /// A press on the canvas. Promise's Move and Gwarp act on the picture in
    /// hand alone, never the ground, and its sheet takes the canvas while
    /// it's open.
    pub fn press(&mut self, x: f32, y: f32, control: bool) {
        if self.bench.sheet.is_some() {
            return;
        }
        if self.bench.toolset == Toolset::Promise {
            self.canvas.transforms = self.in_hand();
            let tool = self.canvas.tool();
            if !self.in_hand() && matches!(tool, Kind::Move | Kind::Warp) && !control && !self.canvas.hand_out() {
                self.status = format!("Nothing in hand to {}.", name(tool).to_lowercase());
                return;
            }
        }
        let adjusted = |game: &Game| game.canvas.piece.layer().is_some_and(|layer| !layer.props.adjust.is_none());
        let was = adjusted(self);
        match self.canvas.pointer_down(x, y, control) {
            Some(Pressed::NoLayer) => self.status = "Place a picture first: click one below.".to_owned(),
            // A stroke on an adjusted layer commits the adjustment first.
            Some(Pressed::Started) if was && !adjusted(self) => self.status = "Adjustment applied.".to_owned(),
            Some(Pressed::Started) => self.status.clear(),
            _ => {}
        }
    }

    /// After anything that can change what the tools act on. With no mask
    /// targeted the Brush has nothing to paint: the tool it was taken up
    /// from comes back (Z's). Promise's Move turns and distorts, and its
    /// handles and Gwarp's lattice show, only while a picture is in hand:
    /// over the ground they'd do nothing and never go ([555]).
    pub fn settle(&mut self) {
        if self.canvas.tool() == Kind::Brush && !self.canvas.piece.on_mask() {
            self.canvas.choose_tool(self.bench.brush_from);
        }
        if self.bench.toolset == Toolset::Promise {
            self.canvas.transforms = self.in_hand();
            self.canvas.handles = self.in_hand();
        }
    }

    /// Takes `tool` in hand. The Brush only while a mask is targeted.
    fn choose(&mut self, tool: Kind) -> bool {
        if tool == Kind::Brush && !self.canvas.piece.on_mask() {
            self.status = "The Brush paints a mask: add one, or click a layer's mask first.".to_owned();
            return false;
        }
        let from = self.canvas.tool();
        let chosen = self.canvas.choose_tool(tool);
        if chosen {
            if tool == Kind::Brush && from != Kind::Brush {
                self.bench.brush_from = from;
            }
            if let Some(member) = self.member() {
                self.bench.member = member;
            }
            self.status.clear();
        }
        chosen
    }

    /// The mask Brush in hand with `fore` to paint (0 hides, 255 shows).
    fn hold_brush(&mut self, fore: u8) {
        let from = self.canvas.tool();
        if self.canvas.take_brush(fore) && from != Kind::Brush {
            self.bench.brush_from = from;
        }
    }

    /// Select at its kind `member`, if the mode has it.
    fn pick(&mut self, member: Member) -> bool {
        if !members(self.bench.toolset).contains(&member) || !self.choose(member.tool()) {
            return false;
        }
        if let Some(shape) = member.shape() {
            self.canvas.marquee.shape = shape;
        }
        if let Some(trace) = member.trace() {
            self.canvas.lasso.trace = trace;
        }
        self.canvas.drop_outline();
        self.bench.member = member;
        true
    }

    /// Q: Select at the kind last used, or with Select in hand the next of
    /// the mode's kinds (`back`: the one before).
    fn cycle(&mut self, back: bool) -> bool {
        let kinds = members(self.bench.toolset);
        let next = match self.member().and_then(|member| kinds.iter().position(|&each| each == member)) {
            Some(at) => kinds[(at + if back { kinds.len() - 1 } else { 1 }) % kinds.len()],
            None => self.bench.member,
        };
        self.pick(next)
    }

    /// Does the command `id`, if the round's toolset has it. True if it
    /// did anything; one that can't says why on the status line.
    pub fn command(&mut self, id: &str) -> bool {
        if !has(self.bench.toolset, id) {
            return false;
        }
        // Promise's sheet is modal: Apply or Cancel first.
        if self.bench.sheet.is_some() && !id.starts_with("effect.") {
            self.status = "Apply or Cancel the effect first.".to_owned();
            return false;
        }
        let done = self.run(id);
        self.settle();
        done
    }

    fn run(&mut self, id: &str) -> bool {
        if let Some(tool) = id.strip_prefix("tool.") {
            return match tool {
                "select" => self.pick(self.bench.member),
                "select-next" => self.cycle(false),
                "select-back" => self.cycle(true),
                _ => kinds(self.bench.toolset)
                    .iter()
                    .copied()
                    .find(|&kind| !select::holds(kind) && tool_id(kind) == id)
                    .is_some_and(|kind| self.choose(kind)),
            };
        }
        if let Some(kind) = id.strip_prefix("select.kind.") {
            return Member::from_id(kind).is_some_and(|member| self.pick(member));
        }
        if let Some(how) = id.strip_prefix("combine.") {
            let Some(&how) = how.parse::<usize>().ok().and_then(|at| COMBINES.get(at)) else { return false };
            self.canvas.combine = how;
            return true;
        }
        if let Some(shape) = id.strip_prefix("shape.").and_then(|shape| shape.parse::<usize>().ok()) {
            let Some(&primitive) = Primitive::ALL.get(shape) else { return false };
            self.canvas.choose_stencil(Arc::new(Stencil::primitive(primitive)));
            self.bench.shape = shape;
            return true;
        }
        if let Some(name) = id.strip_prefix("layer.blend.") {
            let Some(blend) = layers::BLENDS.into_iter().find(|&each| layers::blend_name(each) == name) else {
                return false;
            };
            if self.canvas.pressing() || (self.bench.toolset == Toolset::Promise && !self.in_hand()) {
                return false;
            }
            self.canvas.piece.set_blend(blend);
            return true;
        }
        if let Some(kind) = id.strip_prefix("adjustment.") {
            return self.new_adjustment(kind);
        }
        if let Some(axis) = id.strip_prefix("image.axis.").and_then(|axis| axis.parse::<usize>().ok()) {
            let Some(&axis) = Axis::ALL.get(axis) else { return false };
            self.canvas.piece.mirror.axis = axis;
            return true;
        }
        if let Some(kind) = id.strip_prefix("effect.") {
            return match kind {
                "apply" => self.apply_effect(),
                "cancel" => self.cancel_effect(),
                _ => fresh_effect(kind).is_some_and(|effect| self.open_effect(effect)),
            };
        }
        let promise = self.bench.toolset == Toolset::Promise;
        match id {
            "edit.undo" => self.canvas.undo(),
            "edit.redo" => self.canvas.redo(),
            "layer.up" => self.canvas.arrange(Arrange::Up),
            "layer.down" => self.canvas.arrange(Arrange::Down),
            "layer.top" => self.canvas.arrange(Arrange::Top),
            "layer.bottom" => self.canvas.arrange(Arrange::Bottom),
            "layer.delete" => self.canvas.delete_layers(),
            "layer.duplicate" => self.duplicate(),
            "layer.merge" => self.canvas.merge(Merge::Down),
            "layer.merge-visible" => self.canvas.merge(Merge::Visible),
            "layer.flatten" => self.canvas.merge(Merge::Flatten),
            "layer.rasterise" => self.said(
                |game| game.canvas.rasterise(),
                "Rasterised: the mask and the adjustment are in the pixels.",
                "Nothing to rasterise: no mask or adjustment.",
            ),
            "layer.flip-h" | "layer.flip-v" => self.flip(id == "layer.flip-h"),
            "select.all" => self.canvas.selecting(SelectKey::All),
            "select.all-layers" => self.all_layers(),
            "select.load-layer" => self.load_layer(false),
            "select.deselect" => self.canvas.selecting(SelectKey::Deselect),
            "select.reselect" => self.canvas.selecting(SelectKey::Reselect),
            "select.invert" => self.canvas.selecting(SelectKey::Invert),
            // Mod + J with nothing selected duplicates the layers (Z's).
            "select.copy" if self.canvas.selection().is_none() => self.duplicate(),
            "select.copy" => self.canvas.selecting(SelectKey::Copy),
            "select.cut" if promise => self.cut(),
            "select.cut" => self.selected(SelectKey::Cut, "Cut to a new layer."),
            "select.delete" => {
                if promise {
                    self.settle_push();
                }
                self.selected(SelectKey::Delete, "Cleared what's selected.")
            }
            "select.anti-alias" | "select.contiguous" => self.toggle_finish(id == "select.contiguous"),
            "mask.add" => self.mask_op(MaskOp::Add),
            "mask.add-hidden" => self.mask_op(MaskOp::AddHidden),
            "mask.selection" => self.selection_mask(),
            "mask.from-selection" => self.mask_op(MaskOp::FromSelection),
            "mask.invert" => self.mask_op(MaskOp::Invert),
            "mask.apply" => self.mask_op(MaskOp::Apply),
            "mask.toggle" => self.mask_op(MaskOp::Toggle),
            "mask.delete" => self.mask_op(MaskOp::Delete),
            "mask.load" => self.load_layer(true),
            "mask.view" => self.view_mask(),
            "brush.swap" => {
                self.canvas.greys = self.canvas.greys.swapped();
                true
            }
            "brush.reset" => {
                self.canvas.greys = Greys::DEFAULT;
                true
            }
            "image.clip" => {
                self.canvas.clip = !self.canvas.clip;
                true
            }
            "image.mirror" => {
                let on = !self.canvas.piece.mirror.on;
                self.said(
                    |game| game.canvas.set_mirror(on),
                    if on { "Mirror on: twins follow each other." } else { "Mirror off: twins are independent." },
                    "",
                )
            }
            "image.mirror-duplicate" => {
                self.said(|game| game.canvas.mirror_duplicate(), "Mirrored: twins linked.", "Nothing to mirror here.")
            }
            "hand.commit" => self.said(|game| game.commit(), "Committed to the ground.", "Nothing in hand to commit."),
            "hand.throw" => self.throw_away(),
            "adjust.back-out" => self.back_out(),
            _ => false,
        }
    }

    /// What the command `id` asks of the window, if it's one that does and
    /// the round's toolset has it; one that can't says why.
    pub fn ask(&mut self, id: &str) -> Option<Ask> {
        if !matches!(id, "layer.hsl" | "select.feather" | "layer.rename")
            || !has(self.bench.toolset, id)
            || self.bench.sheet.is_some()
            || self.canvas.pressing()
        {
            return None;
        }
        if id == "select.feather" {
            if self.canvas.selection().is_none() {
                self.status = "Nothing is selected.".to_owned();
                return None;
            }
            return Some(Ask::Feather(self.canvas.feather));
        }
        let Some(current) = self.canvas.piece.current() else {
            self.status = "Place a picture first.".to_owned();
            return None;
        };
        Some(if id == "layer.hsl" {
            Ask::Adjust
        } else {
            Ask::Rename(self.canvas.piece.doc.layers.len() - 1 - current)
        })
    }

    /// The feather sheet's Feather: the selection feathered by `radius`
    /// canvas pixels, which the sheet offers next time.
    pub fn feather(&mut self, radius: f32) -> bool {
        if !has(self.bench.toolset, "select.feather") || !radius.is_finite() {
            return false;
        }
        self.canvas.feather = radius.clamp(1.0, 100.0);
        self.selected(SelectKey::Feather, "")
    }

    /// The selected layers copied, each above its own.
    fn duplicate(&mut self) -> bool {
        self.said(|game| game.canvas.duplicate_layers(), "", "Place a picture first.")
    }

    /// The options bar's Mask, while something is selected: with no mask,
    /// one revealing the selection (Alt: hiding it); a layer that has one
    /// gets the selection as its mask.
    fn selection_mask(&mut self) -> bool {
        let masked = self.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some());
        self.mask_op(match (masked, self.canvas.alt.held()) {
            (true, _) => MaskOp::FromSelection,
            (false, false) => MaskOp::Add,
            (false, true) => MaskOp::AddHidden,
        })
    }

    /// Runs `act` and says how it went.
    fn said(&mut self, act: impl FnOnce(&mut Game) -> bool, done: &str, not: &str) -> bool {
        let did = act(self);
        self.status = if did { done } else { not }.to_owned();
        did
    }

    /// A selection's command that needs something selected.
    fn selected(&mut self, key: SelectKey, done: &str) -> bool {
        if self.canvas.selection().is_none() {
            self.status = "Nothing is selected.".to_owned();
            return false;
        }
        self.said(|game| game.canvas.selecting(key), done, "Nothing of this layer is selected.")
    }

    /// The selection tool in hand's anti-alias, or Wand's contiguous.
    fn toggle_finish(&mut self, contiguous: bool) -> bool {
        let canvas = &mut self.canvas;
        let switch = match (canvas.tool(), contiguous) {
            (Kind::Wand, true) => &mut canvas.wand.contiguous,
            (_, true) => return false,
            (Kind::Marquee, false) => &mut canvas.marquee.finish.anti_alias,
            (Kind::Lasso, false) => &mut canvas.lasso.finish.anti_alias,
            (Kind::Quick, false) => &mut canvas.quick.finish.anti_alias,
            (Kind::Wand, false) => &mut canvas.wand.finish.anti_alias,
            _ => return false,
        };
        *switch = !*switch;
        true
    }

    /// Flip, horizontal (`across`) or vertical: the current layer in place;
    /// in Promise's toolset the picture in hand, never the ground.
    fn flip(&mut self, across: bool) -> bool {
        if self.bench.toolset == Toolset::Promise && !self.in_hand() {
            self.status = "Nothing in hand to flip.".to_owned();
            return false;
        }
        self.said(
            |game| game.canvas.flip(Flip { across, down: !across }),
            if across { "Flipped horizontal." } else { "Flipped vertical." },
            "",
        )
    }

    /// A mask command, as Z's: a new mask is targeted with the Brush in
    /// hand, in the colour that undoes its bulk.
    fn mask_op(&mut self, op: MaskOp) -> bool {
        let done = self.canvas.mask_op(op);
        if done && op == MaskOp::Invert && self.canvas.effect().is_some() {
            self.hold_brush(255);
        }
        if done && matches!(op, MaskOp::Add | MaskOp::AddHidden) {
            self.canvas.piece.target_mask(true);
            self.hold_brush(if op == MaskOp::AddHidden { 255 } else { 0 });
        }
        let mask = self.canvas.piece.layer().and_then(|layer| layer.mask.as_ref());
        self.status = match (done, op) {
            (true, MaskOp::Toggle) if mask.is_some_and(|mask| mask.enabled) => "Mask on.",
            (true, MaskOp::Toggle) => "Mask off: it hides nothing.",
            (true, _) => "",
            (false, _) if self.canvas.piece.layer().is_none() => "Place a picture first.",
            (false, MaskOp::Add | MaskOp::AddHidden) => "This layer has a mask already.",
            (false, MaskOp::FromSelection) if self.canvas.selection().is_none() => "Nothing is selected.",
            (false, _) if mask.is_none() => "This layer has no mask.",
            (false, _) => "",
        }
        .to_owned();
        done
    }

    /// The current layer's mask (`mask`), or its pixels' alpha, as the
    /// selection (Shift adds, Alt subtracts): Z's Mod + click on a row's
    /// thumbnail, as a command.
    fn load_layer(&mut self, mask: bool) -> bool {
        let Some(index) = self.canvas.piece.current() else { return false };
        let how = zyme_canvas::canvas::combining(self.canvas.shift.held(), self.canvas.alt.held(), Combine::Replace);
        self.said(|game| game.canvas.load_selection(index, mask, how), "", "Nothing there to select.")
    }

    /// Select ▸ All layers: every layer selected, the top one current.
    fn all_layers(&mut self) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        if count == 0 || self.canvas.stroking() {
            return false;
        }
        self.canvas.piece.choose(count - 1);
        self.canvas.piece.pick_range(0);
        true
    }

    /// The mask viewed alone, or the picture again.
    fn view_mask(&mut self) -> bool {
        let piece = &mut self.canvas.piece;
        if !piece.layer().is_some_and(|layer| layer.mask.is_some()) {
            self.status = "This layer has no mask.".to_owned();
            return false;
        }
        let on = !piece.viewing_mask();
        piece.view_mask(on);
        true
    }

    /// A new adjustment layer above the current one, over the whole canvas
    /// or the selection; with Alt held it's hidden, the Brush's white in
    /// hand to paint it in (Z's).
    fn new_adjustment(&mut self, kind: &str) -> bool {
        let Some(effect) = fresh_effect(kind) else { return false };
        let hides = self.canvas.alt.held();
        if !self.canvas.add_adjustment(effect, hides) {
            return false;
        }
        if hides {
            self.hold_brush(255);
        }
        self.status = format!("{} layer added.", effects::title(effect));
        true
    }

    /// Promise's commit: the picture in hand merged into the ground, its
    /// blend and opacity baked and what hangs off the canvas cropped. An
    /// ADJUST push under way is baked first.
    fn commit(&mut self) -> bool {
        self.settle_push();
        if !self.in_hand() || !self.canvas.merge(Merge::Flatten) {
            return false;
        }
        self.canvas.piece.rename_layer(0, GROUND);
        true
    }

    /// Promise's Delete with nothing selected: the picture in hand thrown
    /// away for good.
    fn throw_away(&mut self) -> bool {
        self.settle_push();
        if !self.in_hand() {
            self.status = "Nothing in hand to throw away.".to_owned();
            return false;
        }
        self.said(|game| game.canvas.delete_layers(), "Thrown away.", "")
    }

    /// Promise's Cut: what's selected lifted out as the new picture in
    /// hand, where it was, and the rest of the one there committed to the
    /// ground without it.
    fn cut(&mut self) -> bool {
        if self.canvas.pressing() {
            return false;
        }
        self.settle_push();
        let lifted = if self.canvas.selection().is_some() { self.canvas.copy() } else { Vec::new() };
        if lifted.is_empty() {
            self.status = "Nothing is selected: nothing to cut.".to_owned();
            return false;
        }
        let name = self.canvas.piece.doc.layers.get(1).map_or_else(|| "Cut".to_owned(), |hand| hand.props.name.clone());
        self.canvas.selecting(SelectKey::Delete);
        if self.in_hand() && !self.commit() {
            return false;
        }
        if !self.canvas.paste(&lifted) {
            return false;
        }
        self.canvas.piece.rename_layer(1, &name);
        self.canvas.selecting(SelectKey::Deselect);
        self.status = "Cut into hand: the rest is in the ground.".to_owned();
        true
    }

    /// Promise's Image command: the picture in hand committed, then the
    /// effect's sheet, previewed on the ground at once.
    fn open_effect(&mut self, effect: Effect) -> bool {
        if self.canvas.pressing() || self.bench.sheet.is_some() {
            return false;
        }
        self.commit();
        let Some(ground) = self.canvas.piece.layer() else { return false };
        self.bench.sheet = Some(Sheet { effect, held: ground.pixels().clone() });
        self.preview_effect(effect);
        self.status = format!("{}: Apply bakes it into the ground.", effects::title(effect));
        true
    }

    /// The ground is the held pixels through `effect`, as Apply leaves it.
    fn preview_effect(&mut self, effect: Effect) -> bool {
        let Some(sheet) = &mut self.bench.sheet else { return false };
        sheet.effect = effect;
        let held = sheet.held.clone();
        let restored = self.canvas.piece.set_layer_pixels(held);
        self.canvas.bake_effect(effect) || restored
    }

    fn apply_effect(&mut self) -> bool {
        let Some(sheet) = self.bench.sheet.take() else { return false };
        self.status = format!("{} applied to the ground.", effects::title(sheet.effect));
        true
    }

    fn cancel_effect(&mut self) -> bool {
        let Some(sheet) = self.bench.sheet.take() else { return false };
        self.canvas.piece.set_layer_pixels(sheet.held);
        self.status = "Cancelled: the ground is as it was.".to_owned();
        true
    }

    /// Promise's ADJUST strip pushed: the current layer (the picture in
    /// hand, or the ground) through `adjust`, live. With a selection it
    /// reaches only inside it, baked as it goes from the pixels the push
    /// found.
    fn push(&mut self, adjust: Adjust) -> bool {
        if self.bench.backed_out || self.canvas.pressing() {
            return false;
        }
        if self.bench.push.is_none() {
            let held = self.canvas.selection().and(self.canvas.piece.layer()).map(|layer| layer.pixels().clone());
            self.bench.push = Some(held);
        }
        let Some(Some(held)) = &self.bench.push else { return self.canvas.piece.adjust_layer(adjust) };
        let Some(layer) = self.canvas.piece.layer() else { return false };
        let pixels = adjusted_within(held, (layer.props.x, layer.props.y), self.canvas.selection(), adjust);
        self.canvas.piece.set_layer_pixels(pixels)
    }

    /// The strip let go: the push baked into the pixels for good, so no
    /// adjustment is left as a value.
    fn let_go(&mut self) -> bool {
        if std::mem::take(&mut self.bench.backed_out) {
            return false;
        }
        match self.bench.push.take() {
            None => false,
            // Inside a selection it baked as it went.
            Some(Some(_)) => true,
            Some(None) => {
                self.canvas.piece.settle_props();
                self.canvas.rasterise()
            }
        }
    }

    /// Esc during a push: the layer as it was, and the rest of the drag
    /// does nothing.
    fn back_out(&mut self) -> bool {
        let Some(held) = self.bench.push.take() else { return false };
        match held {
            Some(held) => {
                self.canvas.piece.set_layer_pixels(held);
            }
            None => {
                self.canvas.piece.adjust_layer(Adjust::default());
                self.canvas.piece.settle_props();
            }
        }
        self.bench.backed_out = true;
        self.status = "Backed out: nothing adjusted.".to_owned();
        true
    }

    /// A push still under way when something commits what it works on:
    /// baked now, as its release would.
    fn settle_push(&mut self) {
        if self.bench.push.is_some() {
            self.let_go();
            self.bench.backed_out = true;
        }
    }

    /// A push is under way: Esc backs out of it.
    pub fn pushing(&self) -> bool {
        self.bench.push.is_some()
    }

    /// The dial `id` moved to `value`, if the mode shows it now. True if
    /// anything changed.
    pub fn dial(&mut self, id: &str, value: f32) -> bool {
        if !value.is_finite() || !self.tool_dials().iter().chain(&self.layer_dials()).any(|dial| dial.id == id) {
            return false;
        }
        let share = value / 100.0;
        if let Some(at) = ADJUST.iter().position(|(dial, ..)| *dial == id) {
            return if self.bench.toolset == Toolset::Promise {
                self.push(adjust_with(Adjust::default(), at, value))
            } else {
                let adjust = self.canvas.piece.layer().map(|layer| layer.props.adjust).unwrap_or_default();
                !self.canvas.pressing() && self.canvas.piece.adjust_layer(adjust_with(adjust, at, value))
            };
        }
        if let Some(at) = ["effect.a", "effect.b", "effect.c"].iter().position(|dial| *dial == id) {
            let Some(effect) = self.canvas.effect() else { return false };
            return self.canvas.adjust_effect(effect_with(effect, at, value));
        }
        if let Some(at) = ["sheet.a", "sheet.b", "sheet.c"].iter().position(|dial| *dial == id) {
            let Some(effect) = self.bench.sheet.as_ref().map(|sheet| effect_with(sheet.effect, at, value)) else {
                return false;
            };
            return self.preview_effect(effect);
        }
        let canvas = &mut self.canvas;
        match id {
            "opacity" => return !canvas.pressing() && canvas.piece.adjust_opacity(share),
            "size" => canvas.settings_mut().size = value.clamp(6.0, zyme_canvas::MAX_SIZE),
            "softness" => canvas.settings_mut().softness = value.clamp(0.0, 1.0),
            "hardness" => canvas.settings_mut().softness = 1.0 - value.clamp(0.0, 1.0),
            "strength" => canvas.settings_mut().strength = value.clamp(0.05, 1.0),
            "radius" => canvas.settings_mut().radius = value.clamp(2.0, 80.0),
            "spacing" => {
                canvas.settings_mut().spacing = share.clamp(zyme_canvas::MIN_SPACING, zyme_canvas::MAX_SPACING);
            }
            "tolerance" => {
                let tolerance = value.clamp(0.0, 255.0) as u8;
                match canvas.tool() {
                    Kind::Quick => canvas.quick.tolerance = tolerance,
                    _ => canvas.wand.tolerance = tolerance,
                }
            }
            "edge" => {
                let feather = value.clamp(0.0, 100.0);
                match canvas.tool() {
                    Kind::Marquee => canvas.marquee.finish.feather = feather,
                    Kind::Lasso => canvas.lasso.finish.feather = feather,
                    Kind::Quick => canvas.quick.finish.feather = feather,
                    _ => canvas.wand.finish.feather = feather,
                }
            }
            "magnet-width" => canvas.lasso.magnet.width = value.clamp(1.0, 40.0),
            "magnet-contrast" => canvas.lasso.magnet.contrast = value.clamp(1.0, 100.0) as u8,
            _ => return false,
        }
        true
    }

    /// The brush settings panel's flow and dynamics, where the options bar
    /// has its button.
    pub fn dynamics(&mut self, set: &Settings) -> bool {
        if !self.options().iter().any(|part| part.part == Part::Dynamics) {
            return false;
        }
        let settings = self.canvas.settings_mut();
        settings.flow = set.flow.clamp(zyme_canvas::MIN_FLOW, 1.0);
        settings.dynamics = set.dynamics;
        true
    }

    /// The dial `id` let go: what it changed is one undo step, or in
    /// Promise's toolset baked for good.
    pub fn dial_released(&mut self, id: &str) -> bool {
        let adjust = ADJUST.iter().any(|(dial, ..)| *dial == id);
        if adjust && self.bench.toolset == Toolset::Promise {
            let baked = self.let_go();
            if baked {
                self.status = "Adjusted for good.".to_owned();
            }
            return baked;
        }
        if adjust || id == "opacity" || id.starts_with("effect.") {
            self.canvas.piece.settle_props();
            return true;
        }
        false
    }

    /// The tool bar, top first: the mode's tools, Select's kinds as one
    /// slot, the Brush only while a mask is targeted (Z's).
    pub fn tool_buttons(&self) -> Vec<Button> {
        let in_hand = self.canvas.tool();
        let mut buttons: Vec<Button> = Vec::new();
        for &tool in kinds(self.bench.toolset) {
            let id = tool_id(tool);
            if buttons.iter().any(|button| button.id == id) || (tool == Kind::Brush && !self.canvas.piece.on_mask()) {
                continue;
            }
            let active = tool_id(in_hand) == id;
            let (name, key) = (name(tool), tools::key(tool));
            buttons.push(Button {
                id: id.to_owned(),
                label: format!("{name}  {key}"),
                hint: format!("{name} — {key}"),
                active,
                key,
                name,
            });
        }
        buttons
    }

    /// The options bar for the tool in hand, in Z's order and words:
    /// Select's kind and modes, what a brush does to an adjustment layer,
    /// the Brush's greys, then the tool's settings. Promise's open sheet
    /// has Apply and Cancel, and nothing else.
    pub fn options(&self) -> Vec<Opt> {
        let (toolset, canvas) = (self.bench.toolset, &self.canvas);
        if self.bench.sheet.is_some() {
            return vec![
                Opt::button("effect.apply", "Apply", "Bake it into the ground — Enter"),
                Opt::button("effect.cancel", "Cancel", "The ground as it was — Esc"),
            ];
        }
        let minimal = toolset == Toolset::Minimal;
        let tool = canvas.tool();
        let mut parts = Vec::new();
        if let Some(member) = self.member() {
            let choices = members(toolset)
                .iter()
                .map(|&each| Choice {
                    id: format!("select.kind.{}", each.id()),
                    name: each.name().to_owned(),
                    glyph: each.glyph(),
                    active: each == member,
                })
                .collect();
            let hint = "The kind of selection — Q the next, Shift+Q the previous";
            parts.push(Opt { choices, ..Opt::button("", format!("{} ▾", member.name()), hint) });
        }
        if tool.makes_selection() && !minimal {
            // Quick only adds or subtracts.
            let quick = tool == Kind::Quick;
            let hints = [
                "New selection".to_owned(),
                "Add to the selection — hold Shift".to_owned(),
                format!("Subtract from the selection — hold {MOD}"),
                format!("Intersect with the selection — hold Shift+{MOD}"),
            ];
            for (at, (how, hint)) in COMBINES.into_iter().zip(hints).enumerate() {
                if quick && !matches!(how, Combine::Add | Combine::Subtract) {
                    continue;
                }
                let active = canvas.combine == how || (quick && at == 1 && canvas.combine != Combine::Subtract);
                parts.push(Opt { id: format!("combine.{at}"), hint, active, ..Opt::new(Part::Combine(at)) });
            }
            parts.push(Opt::new(Part::Rule));
        }
        if let Some(says) = canvas.effect().and_then(|effect| effects::painting(effect, tool, canvas.greys.fore)) {
            parts.push(Opt { label: says, ..Opt::new(Part::Says) });
            parts.push(Opt::new(Part::Rule));
        }
        if tool == Kind::Brush {
            let hint = "Black hides, white reveals — X swaps, Shift + D resets".to_owned();
            parts.push(Opt { id: "brush.swap".to_owned(), hint, ..Opt::new(Part::Greys) });
        }
        if tool == Kind::Shape {
            let choices = SHAPES
                .iter()
                .enumerate()
                .map(|(at, name)| Choice {
                    id: format!("shape.{at}"),
                    name: (*name).to_owned(),
                    glyph: "",
                    active: at == self.bench.shape,
                })
                .collect();
            let label = format!("{} ▾", SHAPES[self.bench.shape]);
            parts.push(Opt { choices, ..Opt::button("", label, "The shape dragged out next") });
        }
        for dial in self.tool_dials() {
            let spacing = dial.id == "spacing";
            let feather = dial.id == "edge";
            // Contiguous sits before Feather, Anti-alias after it.
            if feather && tool == Kind::Wand {
                let button = Opt::button("select.contiguous", "Contiguous", "");
                parts.push(Opt { active: canvas.wand.contiguous, ..button });
            }
            parts.push(Opt::slider(dial));
            if spacing {
                let hint = "Flow, and what varies from dab to dab: size, scatter and flow";
                parts.push(Opt { part: Part::Dynamics, ..Opt::button("", "Dynamics ▾", hint) });
            }
            if feather {
                let active = match tool {
                    Kind::Marquee => canvas.marquee.finish.anti_alias,
                    Kind::Lasso => canvas.lasso.finish.anti_alias,
                    Kind::Quick => canvas.quick.finish.anti_alias,
                    _ => canvas.wand.finish.anti_alias,
                };
                parts.push(Opt { active, ..Opt::button("select.anti-alias", "Anti-alias", "") });
            }
        }
        parts
    }

    /// The bar's line after its settings, Z's: how the tool's press and its
    /// modifiers work.
    pub fn option_line(&self) -> String {
        let (tool, canvas) = (self.canvas.tool(), &self.canvas);
        if self.bench.sheet.is_some() {
            String::new()
        } else if tool == Kind::Move {
            if self.bench.toolset == Toolset::Full { hints::moving() } else { hints::handles() }
        } else if tool.makes_selection() {
            hints::selector(tool, canvas.lasso.trace)
        } else if canvas.piece.on_mask() {
            hints::mask(tool, canvas.greys)
        } else {
            String::new()
        }
    }

    /// What the selection's for, at the bar's right while something is
    /// selected (Z's).
    pub fn selection_options(&self) -> Vec<Opt> {
        if self.canvas.selection().is_none() || self.bench.sheet.is_some() {
            return Vec::new();
        }
        let on_layer = self.canvas.piece.layer().is_some();
        let masked = self.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some());
        let deselect = Opt::button("select.deselect", "Deselect", format!("Deselect — {MOD}+D"));
        let invert = Opt::button("select.invert", "Invert", format!("Invert the selection — {MOD}+Shift+I"));
        let delete = Opt::button("select.delete", "Delete", "Clear what's selected of the layer — Delete");
        let mut parts = match self.bench.toolset {
            Toolset::Full => {
                let mask = if masked {
                    "The selection becomes the layer's mask"
                } else {
                    "Mask the layer to the selection — Alt+click hides it"
                };
                let copy = format!("Copy to a new layer — {MOD}+J");
                let cut = format!("Cut to a new layer, masked — {MOD}+Shift+J");
                vec![
                    deselect,
                    invert,
                    Opt::button("mask.selection", "Mask", mask),
                    Opt::button("select.copy", "Copy up", copy),
                    Opt::button("select.cut", "Cut up", cut),
                    delete,
                ]
            }
            Toolset::Promise => {
                let cut = format!("Cut into hand, the rest committed — {MOD}+X");
                vec![deselect, invert, Opt::button("select.cut", "Cut", cut), delete]
            }
            Toolset::Minimal => {
                let cut = format!("Cut to a new layer — {MOD}+Shift+J");
                vec![deselect, Opt::button("select.cut", "Cut up", cut), delete]
            }
        };
        for part in &mut parts {
            part.enabled = on_layer || matches!(part.id.as_str(), "select.deselect" | "select.invert");
        }
        parts
    }

    /// The tool in hand's dials, Z's: a brush's size, spacing, softness (the
    /// Brush's hardness) and strength (its opacity), Blur's radius, and a
    /// selection tool's own. Minimal has size, softness, strength and radius.
    pub fn tool_dials(&self) -> Vec<Dial> {
        if self.bench.sheet.is_some() {
            return Vec::new();
        }
        let (toolset, canvas) = (self.bench.toolset, &self.canvas);
        let (tool, settings) = (canvas.tool(), canvas.settings());
        let minimal = toolset == Toolset::Minimal;
        let mut dials = Vec::new();
        if tool.sized() {
            let size = Dial::new("size", "Size", settings.size, 6.0, zyme_canvas::MAX_SIZE);
            dials.push(Dial { curve: 2.0, ..size });
        }
        if tool.takes_tip() && !minimal {
            dials.push(Dial::new("spacing", "Spacing", settings.spacing * 100.0, 1.0, 200.0));
        }
        if tool.is_brush() {
            let brush = tool == Kind::Brush;
            dials.push(if brush {
                Dial::share("hardness", "Hardness", 1.0 - settings.softness, 0.0)
            } else {
                Dial::share("softness", "Softness", settings.softness, 0.0)
            });
            dials.push(Dial::share("strength", if brush { "Opacity" } else { "Strength" }, settings.strength, 0.05));
            if tool == Kind::Blur {
                dials.push(Dial::new("radius", "Radius", settings.radius, 2.0, 80.0));
            }
        }
        if minimal {
            return dials;
        }
        if self.member() == Some(Member::Magnetic) {
            let magnet = canvas.lasso.magnet;
            dials.push(Dial::new("magnet-width", "Width", magnet.width, 1.0, 40.0));
            dials.push(Dial::new("magnet-contrast", "Contrast", f32::from(magnet.contrast), 1.0, 100.0));
        }
        let (tolerance, edge) = match tool {
            Kind::Marquee => (None, canvas.marquee.finish.feather),
            Kind::Lasso => (None, canvas.lasso.finish.feather),
            Kind::Quick => (Some(canvas.quick.tolerance), canvas.quick.finish.feather),
            Kind::Wand => (Some(canvas.wand.tolerance), canvas.wand.finish.feather),
            _ => return dials,
        };
        if let Some(tolerance) = tolerance {
            dials.push(Dial::new("tolerance", "Tolerance", f32::from(tolerance), 0.0, 255.0));
        }
        dials.push(Dial::new("edge", "Feather", edge, 0.0, 100.0));
        dials
    }

    /// What Promise's strips, or its open sheet's sliders, are for: the
    /// app's own titles.
    pub fn layer_title(&self) -> String {
        if let Some(sheet) = &self.bench.sheet {
            return effects::title(sheet.effect).to_uppercase();
        }
        if self.in_hand() { "ADJUST · IN HAND" } else { "ADJUST · THE GROUND" }.to_owned()
    }

    /// The current layer's dials: Adjust's five (Promise's are jog strips,
    /// baked at the release), an adjustment layer's settings in Full, and
    /// outside Minimal its opacity. Promise's open sheet has its effect's.
    pub fn layer_dials(&self) -> Vec<Dial> {
        if let Some(sheet) = &self.bench.sheet {
            return effect_dials(sheet.effect, ["sheet.a", "sheet.b", "sheet.c"]);
        }
        let Some(layer) = self.canvas.piece.layer() else { return Vec::new() };
        let toolset = self.bench.toolset;
        let mut dials = match (layer.effect, toolset) {
            (Some(effect), _) => effect_dials(effect, ["effect.a", "effect.b", "effect.c"]),
            (None, Toolset::Promise) => ADJUST
                .iter()
                .map(|&(id, label, limit)| Dial { jog: true, ..Dial::new(id, label, 0.0, -limit, limit) })
                .collect(),
            (None, _) => ADJUST
                .iter()
                .zip(adjust_values(layer.props.adjust))
                .map(|(&(id, label, limit), value)| Dial::new(id, label, value, -limit, limit))
                .collect(),
        };
        if toolset == Toolset::Full || self.in_hand() {
            dials.push(Dial::new("opacity", "Opacity", layer.props.opacity * 100.0, 0.0, 100.0));
        }
        dials
    }

    /// The menu bar: Z's Edit, Image, Layer and Select in Z's order and
    /// words, less what a round hasn't (`apps/impress.md` §3), in Full;
    /// what's left of them in Minimal; Promise's own Edit, Image and Select.
    pub fn menus(&self) -> Vec<Menu> {
        let toolset = self.bench.toolset;
        let piece = &self.canvas.piece;
        let on_layer = piece.layer().is_some();
        let selected = self.canvas.selection().is_some();
        let edit = if toolset == Toolset::Promise {
            let hand = self.in_hand();
            vec![
                Item::new("hand.commit", "Commit to the ground", "Enter", hand),
                Item::new("hand.throw", "Throw away", if selected { "" } else { "Delete" }, hand),
                Item::rule(),
                Item::new("select.cut", "Cut", "Mod+X", selected),
                Item::new("select.delete", "Clear", "Delete", selected),
                Item::rule(),
                Item::new("layer.flip-h", "Flip horizontal", "H", hand),
                Item::new("layer.flip-v", "Flip vertical", "Shift+H", hand),
            ]
        } else {
            vec![
                Item::new("edit.undo", "Undo", "Mod+Z", self.canvas.piece.can_undo()),
                Item::new("edit.redo", "Redo", "Mod+Shift+Z", self.canvas.piece.can_redo()),
                Item::rule(),
                Item::new("select.cut", "Cut to new layer", "Mod+Shift+J", selected && on_layer),
                Item::new("select.copy", "Copy to new layer", "Mod+J", selected && on_layer),
                Item::new("select.delete", "Clear", "Delete", selected && on_layer),
            ]
        };
        let image = if toolset == Toolset::Promise {
            vec![
                Item::new("effect.blur", "Blur…", "", true),
                Item::new("effect.noise", "Dust…", "", true),
                Item::new("effect.hsv", "Hue/Saturation…", "", true),
            ]
        } else {
            let mirror = piece.mirror;
            let axis = |axis| if mirror.axis == axis { "✓" } else { "" };
            vec![
                Item { checked: Some(self.canvas.clip), ..Item::new("image.clip", "Clip to canvas", "C", true) },
                Item::rule(),
                Item::sub(
                    "Mirror",
                    true,
                    vec![
                        Item::new(
                            "image.mirror",
                            if mirror.on { "Turn mirror off" } else { "Turn mirror on" },
                            "Y",
                            true,
                        ),
                        Item::rule(),
                        Item::new("image.axis.0", "Vertical axis", axis(Axis::Vertical), true),
                        Item::new("image.axis.1", "Horizontal axis", axis(Axis::Horizontal), true),
                        Item::new("image.axis.2", "Both axes", axis(Axis::Both), true),
                        Item::rule(),
                        Item::new("image.mirror-duplicate", "Mirror duplicate", "Shift+Y", on_layer),
                    ],
                ),
            ]
        };
        let select = vec![
            Item::new("select.all", "All", "Mod+A", true),
            Item::new("select.all-layers", "All layers", "", on_layer),
            Item::new("select.deselect", "Deselect", "Mod+D", selected),
            Item::new("select.reselect", "Reselect", "Mod+Shift+D", true),
            Item::new("select.invert", "Inverse", "Mod+Shift+I", selected),
            Item::rule(),
            Item::new("select.feather", "Feather…", "Shift+F6", selected),
        ];
        [
            Menu { title: "Edit", items: kept(toolset, edit) },
            Menu { title: "Image", items: kept(toolset, image) },
            Menu { title: "Layer", items: if toolset == Toolset::Promise { Vec::new() } else { self.layer_items() } },
            Menu { title: "Select", items: kept(toolset, select) },
        ]
        .into_iter()
        .filter(|menu| !menu.items.is_empty())
        .collect()
    }

    /// Rasterise has something to bake: pixels with a mask or an adjustment.
    fn can_rasterise(&self) -> bool {
        self.canvas
            .piece
            .layer()
            .is_some_and(|layer| !layer.is_adjustment() && (layer.mask.is_some() || !layer.props.adjust.is_none()))
    }

    /// The Layer menu, and a layer row's right-click: Z's.
    pub fn layer_items(&self) -> Vec<Item> {
        let piece = &self.canvas.piece;
        let layer = piece.layer();
        let (on_layer, several) = (layer.is_some(), piece.selected().len() > 1);
        let pixels = layer.is_some_and(|layer| !layer.is_adjustment());
        let masked = layer.is_some_and(|layer| layer.mask.is_some());
        let shown = piece.doc.layers.iter().filter(|layer| layer.props.visible).count();
        let mut items = vec![
            Item::sub(
                "New adjustment layer",
                true,
                vec![
                    Item::new("adjustment.blur", "Blur", "", true),
                    Item::new("adjustment.noise", "Dust", "", true),
                    Item::new("adjustment.hsv", "Hue/Saturation/Lightness", "", true),
                ],
            ),
            Item::rule(),
            Item::new("layer.rename", "Rename layer…", "double-click", on_layer),
        ];
        items.extend(self.stack_items());
        items.extend([
            Item::rule(),
            Item::new("mask.add", "Add mask", "M", on_layer && !masked),
            Item::new("mask.add-hidden", "Add mask, hiding", "Shift+M", on_layer && !masked),
            Item::sub("Mask", masked, self.mask_items()),
            Item::rule(),
            Item::new("layer.hsl", "Hue/Saturation", "Mod+U", on_layer),
            Item::new("layer.rasterise", "Rasterise", "", self.can_rasterise()),
            Item::rule(),
            Item::new("layer.flip-h", "Flip horizontal", "H", pixels),
            Item::new("layer.flip-v", "Flip vertical", "Shift+H", pixels),
            Item::sub(
                "Arrange",
                piece.doc.layers.len() > 1,
                vec![
                    Item::new("layer.top", "Bring to front", "Mod+Shift+]", true),
                    Item::new("layer.up", "Bring forward", "Mod+]", true),
                    Item::new("layer.down", "Send backward", "Mod+[", true),
                    Item::new("layer.bottom", "Send to back", "Mod+Shift+[", true),
                ],
            ),
            Item::rule(),
            self.merge_item(several),
            Item::new("layer.merge-visible", "Merge visible", "Mod+Shift+E", shown > 1),
            Item::new("layer.flatten", "Flatten image", "", !piece.doc.layers.is_empty()),
        ]);
        kept(self.bench.toolset, items)
    }

    /// Duplicate and Delete, named for one layer or several.
    fn stack_items(&self) -> [Item; 2] {
        let piece = &self.canvas.piece;
        let (on_layer, several) = (piece.layer().is_some(), piece.selected().len() > 1);
        // With a selection their keys are the selection's.
        let key = |key| if self.canvas.selection().is_some() { "" } else { key };
        let (duplicate, delete) =
            if several { ("Duplicate layers", "Delete layers") } else { ("Duplicate layer", "Delete layer") };
        [
            Item::new("layer.duplicate", duplicate, key("Mod+J"), on_layer),
            Item::new("layer.delete", delete, key("Delete"), on_layer),
        ]
    }

    fn merge_item(&self, several: bool) -> Item {
        let piece = &self.canvas.piece;
        let below = piece.current().and_then(|at| at.checked_sub(1)).is_some_and(|at| !piece.is_adjustment(at));
        Item::new("layer.merge", if several { "Merge selected" } else { "Merge down" }, "Mod+E", several || below)
    }

    /// Layer ▸ Mask, and a mask thumbnail's right-click: Z's.
    pub fn mask_items(&self) -> Vec<Item> {
        let piece = &self.canvas.piece;
        let layer = piece.layer();
        let mask = layer.and_then(|layer| layer.mask.as_ref());
        let on = mask.is_some();
        // An adjustment layer always has its mask.
        let own = on && layer.is_some_and(|layer| !layer.is_adjustment());
        let selected = self.canvas.selection().is_some();
        let items = vec![
            Item::new("mask.invert", "Invert", "Mod+I", on),
            Item::new("mask.from-selection", "Replace with selection", "", on && selected),
            Item::new("mask.load", "Load as selection", "Mod+click", on),
            Item::new("mask.view", if piece.viewing_mask() { "View the piece" } else { "View alone" }, "\\", on),
            Item::rule(),
            Item::new("mask.apply", "Apply", "", own),
            Item::new(
                "mask.toggle",
                if mask.is_some_and(|mask| mask.enabled) { "Disable" } else { "Enable" },
                "Shift+click",
                on,
            ),
            Item::new("mask.delete", "Delete", "", own),
        ];
        kept(self.bench.toolset, items)
    }

    /// A right-click on the canvas: Z's Select and Edit items that apply,
    /// then the current layer's own; Promise's are its picture in hand's.
    pub fn canvas_items(&self) -> Vec<Item> {
        let toolset = self.bench.toolset;
        let piece = &self.canvas.piece;
        let on_layer = piece.layer().is_some();
        let selected = self.canvas.selection().is_some();
        let mut items = if selected {
            vec![
                Item::new("select.deselect", "Deselect", "Mod+D", true),
                Item::new("select.invert", "Select inverse", "Mod+Shift+I", true),
                Item::new("select.feather", "Feather…", "Shift+F6", true),
                Item::rule(),
            ]
        } else {
            vec![
                Item::new("select.all", "Select all", "Mod+A", true),
                Item::new("select.reselect", "Reselect", "Mod+Shift+D", true),
                Item::rule(),
            ]
        };
        if toolset == Toolset::Promise {
            items.extend(self.menus().into_iter().filter(|menu| menu.title == "Edit").flat_map(|menu| menu.items));
            return kept(toolset, items);
        }
        if selected {
            items.extend([
                Item::new("select.copy", "Copy to new layer", "Mod+J", on_layer),
                Item::new("select.cut", "Cut to new layer", "Mod+Shift+J", on_layer),
                Item::new("select.delete", "Clear", "Delete", on_layer),
                Item::rule(),
            ]);
        }
        items.extend([
            Item::new("edit.undo", "Undo", "Mod+Z", self.canvas.piece.can_undo()),
            Item::new("edit.redo", "Redo", "Mod+Shift+Z", self.canvas.piece.can_redo()),
        ]);
        if on_layer {
            let masked = piece.layer().is_some_and(|layer| layer.mask.is_some());
            let pixels = piece.layer().is_some_and(|layer| !layer.is_adjustment());
            let mut mask = vec![
                Item::new("mask.add", "Add mask", "M", !masked),
                Item::new("mask.add-hidden", "Add mask, hiding", "Shift+M", !masked),
                Item::rule(),
            ];
            mask.extend(self.mask_items());
            items.extend([Item::rule(), Item::sub("Mask", true, mask)]);
            items.extend(self.stack_items());
            items.extend([
                Item::new("layer.flip-h", "Flip horizontal", "H", pixels),
                Item::new("layer.flip-v", "Flip vertical", "Shift+H", pixels),
                Item::new("layer.rasterise", "Rasterise", "", self.can_rasterise()),
                self.merge_item(piece.selected().len() > 1),
            ]);
        }
        kept(toolset, items)
    }

    /// A click on the row `row` from the top: that layer current (its
    /// pixels the brushes' target). Full's Mod + click adds it to the
    /// selected ones, or takes it out, and Shift + click selects the range.
    pub fn pick_row(&mut self, row: usize, command: bool) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        if self.canvas.stroking() || self.bench.toolset == Toolset::Promise {
            return false;
        }
        let several = self.bench.toolset == Toolset::Full;
        let piece = &mut self.canvas.piece;
        if several && command {
            piece.pick(index);
        } else if several && self.canvas.shift.held() {
            piece.pick_range(index);
        } else {
            piece.choose(index);
            piece.view_mask(false);
        }
        self.settle();
        true
    }

    /// Full's eye on a row: the layer hidden, or shown.
    pub fn toggle_row(&mut self, row: usize) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        self.bench.toolset == Toolset::Full && !self.canvas.pressing() && self.canvas.piece.toggle_visible(index)
    }

    /// A row dragged from `from` to `to`, both from the top: that layer, or
    /// the selected ones with it, moves there. One undo step.
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let (Some(from), Some(to)) = (count.checked_sub(from + 1), count.checked_sub(to + 1)) else { return false };
        has(self.bench.toolset, "layer.up") && self.canvas.move_layer(from, to)
    }

    /// Full's row named `name`. One undo step.
    pub fn rename_row(&mut self, row: usize, name: &str) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        has(self.bench.toolset, "layer.rename")
            && !self.canvas.stroking()
            && self.canvas.piece.rename_layer(index, name)
    }

    /// A click on a row's thumbnail, its pixels' or its mask's (`mask`), as
    /// Z's panel takes it ([96]): that's what the brushes paint. With Mod
    /// (`command`) it loads as the selection; on a mask, Shift disables or
    /// enables it and Alt views it alone. In Minimal, a click on the row.
    pub fn thumb(&mut self, row: usize, mask: bool, command: bool) -> bool {
        if self.bench.toolset != Toolset::Full {
            return self.pick_row(row, false);
        }
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        if self.canvas.stroking() {
            return false;
        }
        let (shift, alt) = (self.canvas.shift.held(), self.canvas.alt.held());
        if command {
            let how = zyme_canvas::canvas::combining(shift, alt, Combine::Replace);
            return self.said(|game| game.canvas.load_selection(index, mask, how), "", "Nothing there to select.");
        }
        self.canvas.piece.choose(index);
        if mask && shift {
            return self.mask_op(MaskOp::Toggle);
        }
        self.canvas.piece.target_mask(mask);
        if mask && alt {
            self.view_mask();
        } else {
            self.canvas.piece.view_mask(false);
        }
        self.settle();
        true
    }
}

/// `held` (a layer's pixels, the layer at `at`) through `adjust` inside
/// `selection`, mixed along a feathered edge: what Promise's ADJUST leaves
/// when something is selected.
fn adjusted_within(
    held: &RgbaImage,
    at: (i32, i32),
    selection: Option<&selection::Selection>,
    adjust: Adjust,
) -> RgbaImage {
    let (width, height) = held.dimensions();
    let whole = Rect::sized(at.0, at.1, width, height);
    let area = selection.map_or(whole, selection::Selection::bounds);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Building;
    use zyme_format::Blend;
    use zyme_impress::deal::Picture;
    use zyme_impress::wire::Blob;

    fn pictures() -> Vec<Picture> {
        (0..5u8)
            .map(|n| {
                let pixels = RgbaImage::from_pixel(400, 300, image::Rgba([200, 40 * n, 40, 255]));
                let bytes = Blob::from(zyme_canvas::export::encode(&pixels).expect("png"));
                Picture { name: format!("p{n}.png"), bytes }
            })
            .collect()
    }

    /// A game with a round dealt in `toolset`, as the deal leaves it.
    fn dealt(toolset: Toolset) -> Game {
        let mut game = Game::new(None);
        game.building = Some(Building::new(1, &pictures(), Shape::default()));
        game.set_up(toolset, Shape::default());
        game
    }

    fn ids(buttons: &[Button]) -> Vec<&str> {
        buttons.iter().map(|button| button.id.as_str()).collect()
    }

    fn layers(game: &Game) -> usize {
        game.canvas.piece.doc.layers.len()
    }

    /// Every command a game's screen offers now: its tools, its options,
    /// their choices, and its menus' items, a right-click's too.
    fn offered(game: &Game) -> Vec<String> {
        fn of(items: Vec<Item>, all: &mut Vec<String>) {
            for item in items {
                all.push(item.id.to_owned());
                of(item.submenu, all);
            }
        }
        let mut all: Vec<String> = game.tool_buttons().into_iter().map(|button| button.id).collect();
        for option in game.options().into_iter().chain(game.selection_options()) {
            all.extend(option.choices.into_iter().map(|choice| choice.id));
            if option.part != Part::Slider {
                all.push(option.id);
            }
        }
        for menu in game.menus() {
            of(menu.items, &mut all);
        }
        for items in [game.canvas_items(), game.layer_items(), game.mask_items()] {
            of(items, &mut all);
        }
        all.retain(|id| !id.is_empty());
        all
    }

    /// Full's menus are Z's ([556]): each line's words and key are in Z's
    /// own menu, in Z's order, so a change to one shows here.
    #[test]
    fn full_s_menus_say_what_z_s_do() {
        fn follow(items: &[Item], z: &str, at: &mut usize) {
            for item in items.iter().filter(|item| !item.is_rule()) {
                let label = format!("\"{}\"", item.label);
                let found = z[*at..].find(&label).unwrap_or_else(|| panic!("Z's menu hasn't {label} here"));
                *at += found + label.len();
                let line = z[*at..].split('}').next().unwrap_or_default();
                let key = item.shortcut.strip_prefix(MOD).unwrap_or(&item.shortcut).replace('\\', "\\\\");
                assert!(
                    key.is_empty() || line.contains(&format!("\"{key}\"")),
                    "{label}'s key is {key}, not Z's {line}"
                );
                follow(&item.submenu, z, at);
            }
        }
        let z = include_str!("../../zyme-z/ui/app.slint");
        let part = |from: &str, to: &str| {
            let start = z.find(from).unwrap_or_else(|| panic!("no {from}"));
            &z[start..start + z[start..].find(to).unwrap_or_else(|| panic!("no {to}"))]
        };
        let mut game = dealt(Toolset::Full);
        assert!(game.land(0) && game.land(1) && game.command("mask.add"));
        let menus = game.menus();
        assert_eq!(menus.iter().map(|menu| menu.title).collect::<Vec<_>>(), ["Edit", "Image", "Layer", "Select"]);
        let layer = part("property <[ZMenuItem]> layer-items: [", "property <[ZMenuItem]> edit-items: [");
        let zs = [
            part("property <[ZMenuItem]> edit-items: [", "\n    ];"),
            part("title: \"Image\"", "title: \"Layer\""),
            layer,
            part("title: \"Select\",", "\n                },"),
        ];
        for (menu, z) in menus.iter().zip(zs) {
            follow(&menu.items, z, &mut 0);
        }
    }

    /// Minimal's menus are Full's lines it has, none with an empty submenu
    /// or a stray rule.
    #[test]
    fn minimal_s_menus_are_full_s_less_what_it_hasn_t() {
        let mut game = dealt(Toolset::Minimal);
        assert!(game.land(0) && game.land(1));
        let menus = game.menus();
        let said: Vec<(&str, Vec<&str>)> =
            menus.iter().map(|menu| (menu.title, menu.items.iter().map(|item| item.label).collect())).collect();
        assert_eq!(
            said,
            [
                ("Edit", vec!["Undo", "Redo", "", "Cut to new layer", "Clear"]),
                ("Layer", vec!["Delete layer", "", "Hue/Saturation", "", "Arrange"]),
                ("Select", vec!["All", "Deselect"]),
            ]
        );
        assert!(game.mask_items().is_empty());
    }

    /// Every toolset builds its canvas in the round's shape ([508]),
    /// Promise's ground too, and a picture lands at its centre.
    #[test]
    fn each_shape_s_canvas_is_its_size() {
        for toolset in Toolset::ALL {
            for shape in Shape::ALL {
                let mut game = Game::new(None);
                game.building = Some(Building::new(1, &pictures(), shape));
                game.set_up(toolset, shape);
                let (width, height) = shape.size();
                assert_eq!(game.canvas.piece.size(), (width, height), "{toolset:?} {shape:?}");
                if toolset == Toolset::Promise {
                    assert_eq!(game.canvas.piece.doc.layers[0].pixels().dimensions(), (width, height));
                }
                assert!(game.land(0));
                let placed = game.canvas.piece.doc.layers.last().expect("placed");
                let (w, h) = placed.pixels().dimensions();
                // 65% of the canvas at most, on whichever side holds it.
                let most = |side: u32| (side as f32 * 0.65).round() as u32;
                assert!(w <= most(width) && h <= most(height), "{shape:?}: {w} × {h}");
                assert!(w.abs_diff(most(width)) <= 1 || h.abs_diff(most(height)) <= 1, "{shape:?}: {w} × {h}");
                let centre = (placed.props.x + w as i32 / 2, placed.props.y + h as i32 / 2);
                assert!((centre.0 - width as i32 / 2).abs() <= 1 && (centre.1 - height as i32 / 2).abs() <= 1);
                assert_eq!(zyme_format::flatten(&game.canvas.piece.doc).dimensions(), (width, height));
            }
        }
    }

    #[test]
    fn each_toolset_s_canvas_has_its_tools_and_no_others() {
        for toolset in Toolset::ALL {
            let mut game = dealt(toolset);
            assert_eq!(game.canvas.piece.size(), Shape::default().size(), "one size for everyone");
            assert_eq!(game.canvas.tool(), Kind::Move);
            assert!(game.land(0));
            for tool in Kind::ALL {
                // The Brush needs a mask to paint, which only Full can add.
                let wanted = kinds(toolset).contains(&tool) && tool != Kind::Brush;
                assert_eq!(game.canvas.choose_tool(tool) && tool != Kind::Brush, wanted, "{toolset:?} {tool:?}");
            }
        }
        let bar = |toolset| {
            let game = dealt(toolset);
            ids(&game.tool_buttons()).join(" ")
        };
        assert_eq!(
            bar(Toolset::Full),
            "tool.move tool.blur tool.noise tool.erase tool.smudge tool.warp tool.select tool.shape"
        );
        assert_eq!(
            bar(Toolset::Promise),
            "tool.move tool.blur tool.noise tool.erase tool.smudge tool.warp tool.select tool.shape"
        );
        assert_eq!(bar(Toolset::Minimal), "tool.move tool.erase tool.blur tool.smudge tool.select");
        // The switches of the app each is named for.
        let canvas = |toolset| canvas(toolset, Shape::default());
        let (full, promise, minimal) = (canvas(Toolset::Full), canvas(Toolset::Promise), canvas(Toolset::Minimal));
        assert!(full.adjustments && full.transforms && !full.confined);
        assert!(full.piece.undo_cap().is_some() && full.piece.keeps());
        assert!(promise.confined && !promise.adjustments);
        assert!(promise.piece.undo_cap().is_none() && !promise.piece.keeps(), "no undo, no kept poses");
        assert_eq!(promise.piece.doc.layers.len(), 1, "Promise's ground");
        assert!(!minimal.adjustments && !minimal.confined && minimal.piece.undo_cap().is_some());
        assert!(full.piece.doc.layers.is_empty() && minimal.piece.doc.layers.is_empty());
    }

    #[test]
    fn a_screen_offers_only_its_toolset_s_commands() {
        for toolset in Toolset::ALL {
            let mut game = dealt(toolset);
            let mut seen = offered(&game);
            assert!(game.land(1));
            seen.extend(offered(&game));
            // With every tool in hand in turn, and something selected.
            for tool in kinds(toolset) {
                game.command(tool_id(*tool));
                seen.extend(offered(&game));
            }
            for &member in members(toolset) {
                assert!(game.command(&format!("select.kind.{}", member.id())), "{toolset:?} {member:?}");
                seen.extend(offered(&game));
            }
            assert!(game.command("select.all"));
            seen.extend(offered(&game));
            assert!(seen.len() > 10, "{toolset:?}");
            for id in &seen {
                assert!(has(toolset, id), "{toolset:?} offers {id}, which it hasn't");
                // Only the five pictures come in, and nothing goes out by hand.
                for word in ["file", "open", "import", "paste", "save", "export", "clipboard"] {
                    assert!(!id.contains(word), "{toolset:?} offers {id}");
                }
            }
        }
        // What a toolset hasn't, it refuses, however it's asked.
        let refused = [
            (
                Toolset::Minimal,
                vec![
                    "mask.add",
                    "adjustment.blur",
                    "layer.merge",
                    "layer.duplicate",
                    "image.mirror",
                    "select.copy",
                    "select.invert",
                    "tool.warp",
                    "tool.noise",
                    "tool.shape",
                    "select.kind.wand",
                    "select.kind.quick",
                    "hand.commit",
                    "effect.blur",
                ],
            ),
            (
                Toolset::Promise,
                vec![
                    "edit.undo",
                    "edit.redo",
                    "mask.add",
                    "adjustment.hsv",
                    "layer.up",
                    "layer.duplicate",
                    "layer.merge",
                    "select.copy",
                    "tool.brush",
                    "image.mirror",
                    "image.clip",
                ],
            ),
            (Toolset::Full, vec!["hand.commit", "hand.throw", "effect.blur", "effect.apply"]),
        ];
        for (toolset, commands) in refused {
            let mut game = dealt(toolset);
            assert!(game.land(0) && game.command("select.all"));
            let before = layers(&game);
            for id in commands {
                assert!(!game.command(id), "{toolset:?} did {id}");
                assert!(!offered(&game).iter().any(|offer| offer == id), "{toolset:?} offers {id}");
            }
            assert_eq!(layers(&game), before);
        }
        // And a dial it doesn't show does nothing.
        let mut minimal = dealt(Toolset::Minimal);
        assert!(minimal.land(0) && minimal.command("tool.blur"));
        assert!(!minimal.dial("spacing", 50.0) && !minimal.dial("opacity", 50.0) && !minimal.dial("tolerance", 9.0));
        let set = minimal.canvas.settings();
        assert!(!minimal.dynamics(&set));
        assert!(minimal.dial("size", 80.0) && minimal.dial("radius", 30.0));
        assert_eq!((minimal.canvas.settings().size, minimal.canvas.settings().radius), (80.0, 30.0));
    }

    #[test]
    fn minimal_selects_cuts_deletes_and_adjusts() {
        let mut game = dealt(Toolset::Minimal);
        assert!(game.land(0));
        // Select's three kinds, on Q.
        assert!(game.command("tool.select"));
        assert_eq!(game.member(), Some(Member::Rectangle));
        assert!(game.command("tool.select-next") && game.command("tool.select-next"));
        assert_eq!(game.member(), Some(Member::Lasso));
        assert!(game.command("tool.select-next"));
        assert_eq!(game.member(), Some(Member::Rectangle), "it comes round");
        // Cut lifts what's selected to a layer of its own; Delete clears it.
        assert!(!game.command("select.cut"), "nothing selected");
        assert!(game.command("select.all") && game.command("select.cut"));
        assert_eq!(layers(&game), 2);
        assert!(game.command("select.delete"));
        let clear = |game: &Game| game.canvas.piece.layer().is_some_and(|l| l.pixels().pixels().all(|p| p.0[3] == 0));
        assert!(clear(&game), "what was selected of the layer is gone");
        assert!(game.command("edit.undo") && !clear(&game));
        assert!(game.command("select.deselect") && game.canvas.selection().is_none());
        // Adjust: HSL, brightness and contrast, live, one undo step a slider.
        let labels: Vec<&str> = game.layer_dials().iter().map(|dial| dial.label).collect();
        assert_eq!(labels, ["Hue", "Saturation", "Lightness", "Brightness", "Contrast"]);
        assert!(game.dial("adjust.hue", 60.0) && game.dial("adjust.contrast", -20.0));
        assert!(game.dial_released("adjust.contrast"));
        let adjust = game.canvas.piece.layer().expect("a layer").props.adjust;
        assert_eq!((adjust.hue, adjust.contrast), (60.0, -20.0));
        assert_eq!(game.layer_dials()[0].value, 60.0, "the slider shows it");
        assert!(game.command("edit.undo"));
        assert!(game.canvas.piece.layer().expect("a layer").props.adjust.is_none());
        // Blur and Smieer are brushes with a size, a softness and a strength.
        for tool in ["tool.blur", "tool.smudge", "tool.erase"] {
            assert!(game.command(tool));
            let dials: Vec<&str> = game.tool_dials().iter().map(|dial| dial.id).take(3).collect();
            assert_eq!(dials, ["size", "softness", "strength"], "{tool}");
        }
        assert!(game.command("layer.down") && game.command("layer.delete"));
        assert_eq!(layers(&game), 1);
    }

    #[test]
    fn promise_keeps_a_picture_in_hand_over_a_ground_and_never_goes_back() {
        let mut game = dealt(Toolset::Promise);
        let ground_is_clear = |game: &Game| game.canvas.piece.doc.layers[0].pixels().pixels().all(|p| p.0[3] == 0);
        assert!(!game.in_hand() && ground_is_clear(&game));
        // Move has nothing to act on, and says so.
        game.press(10.0, 10.0, false);
        assert_eq!(game.status, "Nothing in hand to move.");
        assert!(!game.command("hand.commit") && !game.command("hand.throw"));
        // A picture placed is in hand; the next one commits it to the ground.
        assert!(game.land(0) && game.in_hand() && ground_is_clear(&game));
        assert!(game.canvas.transforms, "Move turns the picture in hand");
        assert!(game.land(1) && game.in_hand());
        assert_eq!(layers(&game), 2, "never a stack: the ground and the picture in hand");
        assert!(!ground_is_clear(&game), "the first picture is in the ground");
        assert_eq!(game.canvas.piece.doc.layers[0].props.name, GROUND);
        // No way back.
        assert!(!game.command("edit.undo") && !game.canvas.undo());
        // Delete throws the picture in hand away; Enter commits one.
        assert!(game.command("hand.throw") && !game.in_hand());
        assert!(game.land(2) && game.command("hand.commit") && !game.in_hand());
        assert!(!game.canvas.transforms, "nothing in hand to turn");
        // ADJUST is a push, baked at the release: no value is left.
        assert!(game.land(3));
        let strips = game.layer_dials();
        assert!(strips.iter().take(5).all(|dial| dial.jog && dial.value == 0.0));
        let before = game.canvas.piece.layer().expect("in hand").pixels().clone();
        assert!(game.dial("adjust.brightness", 40.0) && game.pushing());
        assert!(game.dial_released("adjust.brightness") && !game.pushing());
        let hand = game.canvas.piece.layer().expect("in hand");
        assert!(hand.props.adjust.is_none() && *hand.pixels() != before, "baked into the pixels");
        // Esc backs out of a push: nothing adjusted.
        let baked = hand.pixels().clone();
        assert!(game.dial("adjust.hue", 90.0) && game.command("adjust.back-out"));
        assert!(!game.dial("adjust.hue", 120.0), "the rest of the drag does nothing");
        assert!(!game.dial_released("adjust.hue"));
        assert_eq!(*game.canvas.piece.layer().expect("in hand").pixels(), baked);
        // Cut lifts what's selected into hand, the rest committed.
        assert!(game.command("select.all") && game.command("select.cut"));
        assert!(game.in_hand() && game.canvas.selection().is_none());
        assert_eq!(layers(&game), 2);
        // An Image command commits, previews on the ground, and is applied
        // or cancelled; its sheet takes every other command meanwhile.
        let ground = |game: &Game| game.canvas.piece.doc.layers[0].pixels().clone();
        assert!(game.command("effect.hsv") && !game.in_hand() && game.bench.sheet.is_some());
        let held = ground(&game);
        let bar: Vec<String> = game.options().into_iter().map(|option| option.id).collect();
        assert_eq!(bar, ["effect.apply", "effect.cancel"]);
        assert!(!game.command("tool.blur") && !game.land(4), "Apply or Cancel first");
        assert!(game.dial("sheet.a", 120.0));
        assert_ne!(ground(&game), held, "previewed on the ground");
        assert!(game.command("effect.cancel") && game.bench.sheet.is_none());
        assert_eq!(ground(&game), held, "the ground as it was");
        assert!(game.command("effect.hsv") && game.dial("sheet.c", -40.0) && game.command("effect.apply"));
        assert_ne!(ground(&game), held, "applied for good");
        // The hand-in is the two flattened, as any canvas is.
        assert_eq!(zyme_format::flatten(&game.canvas.piece.doc).dimensions(), Shape::default().size());
    }

    #[test]
    fn full_has_z_s_masks_adjustment_layers_and_stack() {
        let mut game = dealt(Toolset::Full);
        assert!(game.land(0) && game.land(1));
        assert_eq!(layers(&game), 2);
        // A mask: targeted, the Brush on the bar and in hand.
        assert!(!game.command("tool.brush"), "the Brush paints a mask and nothing else");
        assert!(game.command("mask.add"));
        assert!(game.canvas.piece.on_mask() && game.canvas.tool() == Kind::Brush);
        assert!(ids(&game.tool_buttons()).contains(&"tool.brush"));
        assert!(game.command("brush.swap") && game.canvas.greys.fore == 255);
        let rows = layers::rows(&game.canvas.piece);
        assert!(rows[0].current && rows[0].has_mask && rows[0].on_mask && !rows[1].has_mask);
        // Its row's pixels clicked: they're the target, and the tool the Brush was taken up from comes back.
        assert!(game.thumb(0, false, false) && !game.canvas.piece.on_mask());
        assert_eq!(game.canvas.tool(), Kind::Move);
        assert!(game.command("mask.invert") && game.command("mask.apply"));
        assert!(game.canvas.piece.layer().is_some_and(|layer| layer.mask.is_none()));
        // An adjustment layer, its settings as dials, one undo step each.
        assert!(game.command("adjustment.hsv"));
        assert_eq!(layers(&game), 3);
        assert_eq!(game.canvas.effect().map(effects::title), Some("Hue/Saturation"));
        assert!(game.dial("effect.a", 90.0) && game.dial_released("effect.a"));
        assert_eq!(game.canvas.effect(), Some(Effect::Hsv { hue: 90.0, saturation: 0.0, lightness: 0.0 }));
        assert!(game.command("edit.undo") && game.command("edit.undo"));
        assert_eq!(layers(&game), 2);
        // The stack: rows picked (with Mod, several), hidden, duplicated,
        // merged, blended.
        assert!(game.pick_row(1, false) && layers::rows(&game.canvas.piece)[1].current);
        assert!(game.pick_row(0, true));
        assert_eq!(game.canvas.piece.selected().len(), 2);
        assert!(game.command("select.all-layers") && game.canvas.piece.selected().len() == 2);
        // The lower layer: the upper one's mask, black, was applied to it.
        assert!(game.pick_row(1, false) && game.command("select.load-layer") && game.canvas.selection().is_some());
        assert!(game.command("select.deselect"));
        assert!(game.pick_row(0, false) && game.toggle_row(0) && !layers::rows(&game.canvas.piece)[0].visible);
        assert!(game.toggle_row(0) && game.command("layer.duplicate"));
        assert_eq!(layers(&game), 3);
        assert!(game.command("layer.blend.multiply"));
        assert_eq!(game.canvas.piece.layer().map(|layer| layer.props.blend), Some(Blend::Multiply));
        assert!(game.command("layer.merge") && layers(&game) == 2);
        assert!(game.command("layer.flip-h") && game.command("layer.flatten") && layers(&game) == 1);
        // Selections: every kind, the modes, copy and cut to a new layer.
        assert!(game.command("select.kind.wand") && game.command("combine.1"));
        assert_eq!((game.canvas.tool(), game.canvas.combine), (Kind::Wand, Combine::Add));
        assert!(game.dial("tolerance", 12.0) && game.canvas.wand.tolerance == 12);
        assert!(game.command("select.all") && game.command("select.copy") && layers(&game) == 2);
        assert!(game.command("select.deselect") && game.command("select.reselect") && game.command("select.invert"));
        // Mirror, Clip to canvas, a shape for the selection.
        assert!(game.command("image.mirror") && game.canvas.piece.mirror.on);
        assert!(game.command("image.axis.2") && game.canvas.piece.mirror.axis == Axis::Both);
        assert!(game.command("image.clip") && !game.canvas.clip);
        assert!(game.command("tool.shape") && game.command("shape.4"));
        assert!(game.options().iter().any(|option| option.label.starts_with("Star")));
        // Every brush has its stroke's spacing, flow and dynamics.
        assert!(game.command("tool.erase") && game.dial("spacing", 25.0));
        let mut set = game.canvas.settings();
        set.dynamics.scatter = 1.2;
        assert!(game.dynamics(&set));
        let settings = game.canvas.settings();
        assert_eq!((settings.spacing, settings.dynamics.scatter), (0.25, 1.2));
    }

    /// [472]: Z's and Promise's names and keys on the bar ([470]), the
    /// hover hint the name and key alone ([473]), the commands' ids unchanged.
    #[test]
    fn gwarp_smieer_and_dust_as_z_and_promise() {
        let full = dealt(Toolset::Full).tool_buttons();
        for (id, label, tip) in [
            ("tool.warp", "Gwarp  G", "Gwarp — G"),
            ("tool.smudge", "Smieer  S", "Smieer — S"),
            ("tool.noise", "Dust  D", "Dust — D"),
            ("tool.blur", "Blur  B", "Blur — B"),
        ] {
            let button = full.iter().find(|button| button.id == id).expect("on Full's bar");
            assert_eq!((button.label.as_str(), button.hint.as_str()), (label, tip));
        }
        // No tool or menu line on screen says the old word.
        for game in Toolset::ALL.map(dealt) {
            for button in game.tool_buttons() {
                assert!(["Warp", "Smudge", "Noise"].iter().all(|old| !button.label.contains(old)), "{}", button.label);
            }
            for item in game.menus().iter().flat_map(|menu| menu.items.iter()) {
                assert!(!item.label.contains("Noise"), "{}", item.label);
            }
        }
    }
}
