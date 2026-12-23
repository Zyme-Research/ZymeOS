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
//! takes only the dials the mode shows. The window draws what
//! [`Game::tool_buttons`], [`Game::option_buttons`], [`Game::tool_dials`],
//! [`Game::layer_dials`], [`Game::layer_buttons`] and [`Game::menus`] say,
//! so a mode's screen is its tool set and nothing else.
//!
//! Nothing here opens, imports, pastes, saves or exports: the five dealt
//! pictures are the only way in ([`Game::land`]) and the hand-in the only
//! way out, in every mode. Brush tips and the `.zb` shape library stay out
//! too: they're files on a player's own machine, and a round's material is
//! the same for everyone.

use std::sync::Arc;

use image::RgbaImage;
use zyme_canvas::keys::{CanvasKey, MOD};
use zyme_canvas::rect::Rect;
use zyme_canvas::select::{self, Member};
use zyme_canvas::{
    Arrange, Axis, Canvas, Cap, Combine, Flip, Greys, Ground, Kind, MaskOp, Merge, Pressed, Primitive, SelectKey,
    Stencil, Unlimited, selection,
};
use zyme_format::{Adjust, Blend, Effect, Layer};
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
    const MINIMAL_COMMANDS: [&str; 10] = [
        "edit.undo",
        "edit.redo",
        "layer.up",
        "layer.down",
        "layer.top",
        "layer.bottom",
        "layer.delete",
        "select.all",
        "select.deselect",
        "select.delete",
    ];
    const PROMISE_COMMANDS: [&str; 12] = [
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
        "shape.place",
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

/// A tool's name on the bar: Z's and Promise's, so Gwarp, Smieer and Dust
/// are Deck's names on G, S and D ([470], [472]). Only what's shown: the
/// commands ([`tool_id`]) keep `warp`, `smudge` and `noise`.
pub fn name(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "Move",
        Kind::Blur => "Blur",
        Kind::Noise => "Dust",
        Kind::Erase => "Erase",
        Kind::Brush => "Brush",
        Kind::Smudge => "Smieer",
        Kind::Warp => "Gwarp",
        Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand => "Select",
        Kind::Shape => "Shape",
    }
}

/// A tool's key, Z's and Promise's: Q for every kind of Select.
pub fn key(tool: Kind) -> &'static str {
    match tool {
        Kind::Move => "V",
        Kind::Blur => "B",
        Kind::Noise => "D",
        Kind::Erase => "E",
        Kind::Brush => "P",
        Kind::Smudge => "S",
        Kind::Warp => "G",
        Kind::Marquee | Kind::Lasso | Kind::Quick | Kind::Wand => "Q",
        Kind::Shape => "U",
    }
}

/// A tool's hover hint on the bar, as Z's, its name and its key:
/// "Gwarp — G", "Blur — B" ([473]).
pub fn hint(tool: Kind) -> String {
    format!("{} — {}", name(tool), key(tool))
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

const COMBINES: [(Combine, &str); 4] = [
    (Combine::Replace, "New"),
    (Combine::Add, "Add"),
    (Combine::Subtract, "Subtract"),
    (Combine::Intersect, "Intersect"),
];

const BLENDS: [(Blend, &str, &str); 5] = [
    (Blend::Normal, "layer.blend.normal", "Normal"),
    (Blend::Multiply, "layer.blend.multiply", "Multiply"),
    (Blend::Screen, "layer.blend.screen", "Screen"),
    (Blend::Darken, "layer.blend.darken", "Darken"),
    (Blend::Lighten, "layer.blend.lighten", "Lighten"),
];

/// The Shape tool's shapes: the canvas's seven primitives, by its picker's
/// order (`Primitive::ALL`). No `.zb` library: that's a player's own files.
const SHAPES: [&str; 7] = ["Circle", "Rectangle", "Rounded rectangle", "Triangle", "Star", "Ring", "Hexagon"];

/// The whole-layer effects, Z's adjustment kinds and Promise's Image
/// commands: (the command's last part, a fresh effect's title).
const EFFECTS: [&str; 3] = ["blur", "noise", "hsv"];

/// A new effect of the kind `index` of [`EFFECTS`], as Z's and Promise's
/// start: a blur and a grain that show at once, an HSV at 0 to be tuned.
fn fresh_effect(index: usize) -> Option<Effect> {
    match index {
        0 => Some(Effect::Blur { radius: 12.0 }),
        1 => Some(Effect::Noise { amount: 0.15, size: 1, seed: fastrand::u32(..) }),
        2 => Some(Effect::Hsv { hue: 0.0, saturation: 0.0, lightness: 0.0 }),
        _ => None,
    }
}

/// An effect's settings as dials, in Z's ranges: Blur its Radius, Dust
/// its Amount and Size, Hue/Saturation its three.
fn effect_dials(effect: Effect, ids: [&'static str; 3]) -> Vec<Dial> {
    let [a, b, c] = ids;
    match effect {
        Effect::Blur { radius } => vec![Dial::new(a, "Radius", radius, 0.0, 200.0)],
        Effect::Noise { amount, size, .. } => {
            vec![Dial::new(a, "Amount", amount * 100.0, 0.0, 100.0), Dial::new(b, "Size", size as f32, 1.0, 32.0)]
        }
        Effect::Hsv { hue, saturation, lightness } => vec![
            Dial::new(a, "Hue", hue, -180.0, 180.0),
            Dial::new(b, "Saturation", saturation, -100.0, 100.0),
            Dial::new(c, "Lightness", lightness, -100.0, 100.0),
        ],
    }
}

/// `effect` with the dial at `place` moved to `value`, its kind and its
/// grain's seed kept.
fn effect_with(effect: Effect, place: usize, value: f32) -> Effect {
    let value = if value.is_finite() { value } else { 0.0 };
    match (effect, place) {
        (Effect::Blur { .. }, 0) => Effect::Blur { radius: value.clamp(0.0, 200.0) },
        (Effect::Noise { size, seed, .. }, 0) => Effect::Noise { amount: value.clamp(0.0, 100.0) / 100.0, size, seed },
        (Effect::Noise { amount, seed, .. }, 1) => Effect::Noise { amount, size: value.clamp(1.0, 32.0) as u32, seed },
        (Effect::Hsv { saturation, lightness, .. }, 0) => {
            Effect::Hsv { hue: value.clamp(-180.0, 180.0), saturation, lightness }
        }
        (Effect::Hsv { hue, lightness, .. }, 1) => {
            Effect::Hsv { hue, saturation: value.clamp(-100.0, 100.0), lightness }
        }
        (Effect::Hsv { hue, saturation, .. }, 2) => {
            Effect::Hsv { hue, saturation, lightness: value.clamp(-100.0, 100.0) }
        }
        (effect, _) => effect,
    }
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

/// A button: a command by its id, or (with `choices`) a list of them to
/// pick from. `hint` is what the status line says while the pointer is on
/// it (a tool's, [`hint`]); empty for none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Button {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub active: bool,
    pub choices: Vec<Choice>,
    /// A tool's key letter, which picks its Plain icon (`ZIcons.tool`),
    /// and its name under the icon; empty for any other button.
    pub key: &'static str,
    pub name: &'static str,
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

impl Button {
    fn new(id: &str, label: impl Into<String>) -> Button {
        Button { id: id.to_owned(), label: label.into(), ..Button::default() }
    }

    fn lit(mut self, active: bool) -> Button {
        self.active = active;
        self
    }

    fn hinted(mut self, hint: String) -> Button {
        self.hint = hint;
        self
    }
}

/// A slider: a setting by its id, whole numbers between `min` and `max`.
/// A `jog` is Promise's strip: it holds no value, only a push of up to
/// `max` either way, baked when it's let go.
#[derive(Debug, Clone, PartialEq)]
pub struct Dial {
    pub id: &'static str,
    pub label: &'static str,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub jog: bool,
}

impl Dial {
    fn new(id: &'static str, label: &'static str, value: f32, min: f32, max: f32) -> Dial {
        Dial { id, label, value: value.round().clamp(min, max), min, max, jog: false }
    }
}

/// A menu of the building's menu bar (Full's and Promise's).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// A line of a menu: a command, its key as a hint, and a tick for a switch
/// that's on. No id is a rule between groups.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: String,
    pub checked: Option<bool>,
}

impl Item {
    fn new(id: &'static str, label: &'static str) -> Item {
        Item { id, label, ..Item::default() }
    }

    fn key(id: &'static str, label: &'static str, shortcut: &str) -> Item {
        Item { shortcut: shortcut.replace("Mod", MOD), ..Item::new(id, label) }
    }

    fn switch(id: &'static str, label: &'static str, shortcut: &str, on: bool) -> Item {
        Item { checked: Some(on), ..Item::key(id, label, shortcut) }
    }

    fn rule() -> Item {
        Item::default()
    }
}

/// A row of the layer list, top first.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub name: String,
    pub current: bool,
    /// One of several selected layers, beside the current one.
    pub selected: bool,
    pub visible: bool,
    /// It has a mask; `on_mask`, and the brushes paint it.
    pub mask: bool,
    pub on_mask: bool,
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
        match self.canvas.pointer_down(x, y, control) {
            Some(Pressed::NoLayer) => self.status = "Place a picture first: click one below.".to_owned(),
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
            let Some(&(how, _)) = how.parse::<usize>().ok().and_then(|at| COMBINES.get(at)) else { return false };
            self.canvas.combine = how;
            return true;
        }
        if let Some(shape) = id.strip_prefix("shape.").and_then(|shape| shape.parse::<usize>().ok()) {
            let Some(&primitive) = Primitive::ALL.get(shape) else { return false };
            self.canvas.choose_stencil(Arc::new(Stencil::primitive(primitive)));
            self.bench.shape = shape;
            return true;
        }
        if let Some(&(blend, ..)) = BLENDS.iter().find(|(_, blend, _)| *blend == id) {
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
                _ => EFFECTS.iter().position(|&each| each == kind).is_some_and(|at| self.open_effect(at)),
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
            "layer.duplicate" => self.canvas.duplicate_layers(),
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
            "select.feather" => self.selected(SelectKey::Feather, ""),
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
            "shape.place" => self.canvas.key(CanvasKey::Place(Combine::Replace)),
            "mask.add" => self.mask_op(MaskOp::Add),
            "mask.add-hidden" => self.mask_op(MaskOp::AddHidden),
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
        let masked = self.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some());
        self.status = match (done, op) {
            (true, _) => "",
            (false, _) if self.canvas.piece.layer().is_none() => "Place a picture first.",
            (false, MaskOp::Add | MaskOp::AddHidden) => "This layer has a mask already.",
            (false, MaskOp::FromSelection) => "Nothing is selected.",
            (false, _) if !masked => "This layer has no mask.",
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
        let Some(effect) = EFFECTS.iter().position(|&each| each == kind).and_then(fresh_effect) else { return false };
        let hides = self.canvas.alt.held();
        if !self.canvas.add_adjustment(effect, hides) {
            return false;
        }
        if hides {
            self.hold_brush(255);
        }
        self.status = format!("{} layer added.", zyme_canvas::piece::adjustment_name(effect));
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
    fn open_effect(&mut self, kind: usize) -> bool {
        let Some(effect) = fresh_effect(kind) else { return false };
        if self.canvas.pressing() || self.bench.sheet.is_some() {
            return false;
        }
        self.commit();
        let Some(ground) = self.canvas.piece.layer() else { return false };
        self.bench.sheet = Some(Sheet { effect, held: ground.pixels().clone() });
        self.preview_effect(effect);
        self.status = format!("{}: Apply bakes it into the ground.", zyme_canvas::piece::adjustment_name(effect));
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
        self.status = format!("{} applied to the ground.", zyme_canvas::piece::adjustment_name(sheet.effect));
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
            "size" => canvas.settings_mut().size = value.clamp(6.0, 300.0),
            "softness" => canvas.settings_mut().softness = share.clamp(0.0, 1.0),
            "strength" => canvas.settings_mut().strength = share.clamp(0.05, 1.0),
            "radius" => canvas.settings_mut().radius = value.clamp(2.0, 80.0),
            "spacing" => {
                canvas.settings_mut().spacing = share.clamp(zyme_canvas::MIN_SPACING, zyme_canvas::MAX_SPACING);
            }
            "flow" => canvas.settings_mut().flow = share.clamp(zyme_canvas::MIN_FLOW, 1.0),
            "size-jitter" => canvas.settings_mut().dynamics.size_jitter = share.clamp(0.0, 1.0),
            "scatter" => canvas.settings_mut().dynamics.scatter = share.clamp(0.0, zyme_canvas::MAX_SCATTER),
            "flow-jitter" => canvas.settings_mut().dynamics.flow_jitter = share.clamp(0.0, 1.0),
            "feather-by" => canvas.feather = value.clamp(1.0, 100.0),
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
            let label = format!("{}  {}", name(tool), key(tool));
            let button = Button::new(id, label).lit(active).hinted(hint(tool));
            buttons.push(Button { key: key(tool), name: name(tool), ..button });
        }
        // Undo and Redo under the tools, where the mode has them.
        if has(self.bench.toolset, "edit.undo") {
            buttons.push(Button::new("edit.undo", "Undo"));
            buttons.push(Button::new("edit.redo", "Redo"));
        }
        buttons
    }

    /// The options bar, for the tool in hand: Select's kind, mode and
    /// commands, Shape's shape, the Brush's greys. Promise's open sheet
    /// has Apply and Cancel, and nothing else.
    pub fn option_buttons(&self) -> Vec<Button> {
        let (toolset, canvas) = (self.bench.toolset, &self.canvas);
        if self.bench.sheet.is_some() {
            return vec![Button::new("effect.apply", "Apply"), Button::new("effect.cancel", "Cancel")];
        }
        let mut buttons = Vec::new();
        let tool = canvas.tool();
        let selecting = tool.makes_selection();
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
            buttons.push(Button { label: format!("{} ▾", member.name()), choices, ..Button::default() });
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
            buttons.push(Button { label: format!("{} ▾", SHAPES[self.bench.shape]), choices, ..Button::default() });
            if canvas.placed() {
                buttons.push(Button::new("shape.place", "Select the shape"));
            }
        }
        if selecting && toolset != Toolset::Minimal {
            for (at, (how, label)) in COMBINES.iter().enumerate() {
                buttons.push(Button::new(&format!("combine.{at}"), *label).lit(canvas.combine == *how));
            }
            if tool != Kind::Shape {
                let anti_alias = match tool {
                    Kind::Marquee => canvas.marquee.finish.anti_alias,
                    Kind::Lasso => canvas.lasso.finish.anti_alias,
                    Kind::Quick => canvas.quick.finish.anti_alias,
                    _ => canvas.wand.finish.anti_alias,
                };
                buttons.push(Button::new("select.anti-alias", "Anti-alias").lit(anti_alias));
            }
            if tool == Kind::Wand {
                buttons.push(Button::new("select.contiguous", "Contiguous").lit(canvas.wand.contiguous));
            }
        }
        if tool == Kind::Brush {
            let fore = if canvas.greys.fore >= 128 { "white: shows" } else { "black: hides" };
            buttons.push(Button::new("brush.swap", format!("Paints {fore}  X")));
        }
        if canvas.selection().is_some() {
            let commands: &[(&str, &str)] = match toolset {
                Toolset::Full => &[
                    ("select.deselect", "Deselect"),
                    ("select.invert", "Invert"),
                    ("select.feather", "Feather"),
                    ("select.delete", "Clear"),
                    ("select.cut", "Cut to layer"),
                    ("select.copy", "Copy to layer"),
                    ("mask.add", "Mask"),
                ],
                Toolset::Promise => &[
                    ("select.deselect", "Deselect"),
                    ("select.invert", "Invert"),
                    ("select.feather", "Feather"),
                    ("select.delete", "Delete"),
                    ("select.cut", "Cut"),
                ],
                Toolset::Minimal => {
                    &[("select.deselect", "Deselect"), ("select.delete", "Delete"), ("select.cut", "Cut")]
                }
            };
            buttons.extend(commands.iter().map(|(id, label)| Button::new(id, *label)));
        }
        buttons
    }

    /// The tool in hand's dials: a brush's size, softness and strength
    /// (Blur's radius; outside Minimal its spacing, flow and the round
    /// tip's dynamics), and a selection tool's own.
    pub fn tool_dials(&self) -> Vec<Dial> {
        if self.bench.sheet.is_some() {
            return Vec::new();
        }
        let (toolset, canvas) = (self.bench.toolset, &self.canvas);
        let (tool, settings) = (canvas.tool(), canvas.settings());
        let mut dials = Vec::new();
        let percent = |share: f32| share * 100.0;
        if tool.sized() {
            dials.push(Dial::new("size", "Size", settings.size, 6.0, 300.0));
        }
        if tool.is_brush() {
            dials.push(Dial::new("softness", "Softness", percent(settings.softness), 0.0, 100.0));
            dials.push(Dial::new("strength", "Strength", percent(settings.strength), 5.0, 100.0));
            if tool == Kind::Blur {
                dials.push(Dial::new("radius", "Radius", settings.radius, 2.0, 80.0));
            }
            if toolset != Toolset::Minimal && tool.takes_tip() {
                let dynamics = settings.dynamics;
                dials.push(Dial::new("spacing", "Spacing", percent(settings.spacing), 1.0, 200.0));
                dials.push(Dial::new("flow", "Flow", percent(settings.flow), 1.0, 100.0));
                dials.push(Dial::new("size-jitter", "Size jitter", percent(dynamics.size_jitter), 0.0, 100.0));
                dials.push(Dial::new("scatter", "Scatter", percent(dynamics.scatter), 0.0, 500.0));
                dials.push(Dial::new("flow-jitter", "Flow jitter", percent(dynamics.flow_jitter), 0.0, 100.0));
            }
        }
        if toolset == Toolset::Minimal {
            return dials;
        }
        let edge = match tool {
            Kind::Marquee => Some(canvas.marquee.finish.feather),
            Kind::Lasso => Some(canvas.lasso.finish.feather),
            Kind::Quick => Some(canvas.quick.finish.feather),
            Kind::Wand => Some(canvas.wand.finish.feather),
            _ => None,
        };
        match tool {
            Kind::Quick => {
                dials.push(Dial::new("tolerance", "Tolerance", f32::from(canvas.quick.tolerance), 0.0, 255.0))
            }
            Kind::Wand => dials.push(Dial::new("tolerance", "Tolerance", f32::from(canvas.wand.tolerance), 0.0, 255.0)),
            _ => {}
        }
        if self.member() == Some(Member::Magnetic) {
            let magnet = canvas.lasso.magnet;
            dials.push(Dial::new("magnet-width", "Width", magnet.width, 1.0, 40.0));
            dials.push(Dial::new("magnet-contrast", "Contrast", f32::from(magnet.contrast), 1.0, 100.0));
        }
        if let Some(edge) = edge {
            dials.push(Dial::new("edge", "Edge feather", edge, 0.0, 100.0));
        }
        if tool.makes_selection() {
            dials.push(Dial::new("feather-by", "Feather by", canvas.feather, 1.0, 100.0));
        }
        dials
    }

    /// What the dials under the tool's are for.
    pub fn layer_title(&self) -> String {
        if let Some(sheet) = &self.bench.sheet {
            return zyme_canvas::piece::adjustment_name(sheet.effect).to_uppercase();
        }
        match (self.bench.toolset, self.canvas.effect()) {
            (Toolset::Promise, _) if self.in_hand() => "ADJUST THE PICTURE IN HAND".to_owned(),
            (Toolset::Promise, _) => "ADJUST THE GROUND".to_owned(),
            (_, Some(effect)) => format!("{} LAYER", zyme_canvas::piece::adjustment_name(effect).to_uppercase()),
            _ => "ADJUST".to_owned(),
        }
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
                .map(|&(id, label, limit)| Dial { id, label, value: 0.0, min: -limit, max: limit, jog: true })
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

    /// The layer list, top first. Promise's toolset has no stack to show:
    /// its two rows are the picture in hand and the ground.
    pub fn layer_rows(&self) -> Vec<Row> {
        let piece = &self.canvas.piece;
        let current = piece.current();
        piece
            .doc
            .layers
            .iter()
            .enumerate()
            .rev()
            .map(|(at, layer)| Row {
                name: layer.props.name.clone(),
                current: Some(at) == current,
                selected: piece.is_selected(at),
                visible: layer.props.visible,
                mask: layer.mask.is_some(),
                on_mask: Some(at) == current && piece.on_mask(),
            })
            .collect()
    }

    /// The commands under the layer list.
    pub fn layer_buttons(&self) -> Vec<Button> {
        let button = |(id, label): &(&str, &str)| Button::new(id, *label);
        match self.bench.toolset {
            Toolset::Promise if self.bench.sheet.is_some() => Vec::new(),
            Toolset::Promise => {
                let mut buttons: Vec<Button> =
                    [("hand.commit", "Commit"), ("hand.throw", "Throw away")].iter().map(button).collect();
                if self.in_hand() {
                    buttons.push(self.blend_button());
                }
                buttons
            }
            Toolset::Minimal => {
                [("layer.up", "Up"), ("layer.down", "Down"), ("layer.delete", "Delete")].iter().map(button).collect()
            }
            Toolset::Full => {
                let mut buttons: Vec<Button> = [("layer.up", "Up"), ("layer.down", "Down"), ("layer.delete", "Delete")]
                    .iter()
                    .map(button)
                    .collect();
                if self.canvas.piece.layer().is_some() {
                    buttons.push(self.blend_button());
                }
                buttons
            }
        }
    }

    /// The current layer's blend mode, one of the format's five.
    fn blend_button(&self) -> Button {
        let blend = self.canvas.piece.layer().map(|layer| layer.props.blend).unwrap_or_default();
        let choices = BLENDS
            .iter()
            .map(|&(each, id, name)| Choice {
                id: id.to_owned(),
                name: name.to_owned(),
                glyph: "",
                active: each == blend,
            })
            .collect();
        let named = BLENDS.iter().find(|(each, ..)| *each == blend).map_or("Normal", |(_, _, name)| name);
        Button { label: format!("{named} ▾"), choices, ..Button::default() }
    }

    /// The menu bar: Z's menus less its files, clipboard and canvas size
    /// in Full; Promise's Edit, Image and Select; none in Minimal, whose
    /// commands are all buttons.
    pub fn menus(&self) -> Vec<Menu> {
        let piece = &self.canvas.piece;
        let select = |extra: Vec<Item>| {
            let mut items = vec![
                Item::key("select.all", "All", "Mod+A"),
                Item::key("select.deselect", "Deselect", "Mod+D"),
                Item::key("select.reselect", "Reselect", "Mod+Shift+D"),
                Item::key("select.invert", "Invert", "Mod+Shift+I"),
                Item::key("select.feather", "Feather", "Shift+F6"),
            ];
            items.extend(extra);
            Menu { title: "Select", items }
        };
        match self.bench.toolset {
            Toolset::Minimal => Vec::new(),
            Toolset::Promise => vec![
                Menu {
                    title: "Edit",
                    items: vec![
                        Item::key("hand.commit", "Commit to the ground", "Enter"),
                        Item::key("hand.throw", "Throw away", "Del"),
                        Item::rule(),
                        Item::key("select.cut", "Cut into hand", "Mod+X"),
                        Item::key("select.delete", "Delete what's selected", "Del"),
                        Item::rule(),
                        Item::key("layer.flip-h", "Flip horizontal", "H"),
                        Item::key("layer.flip-v", "Flip vertical", "Shift+H"),
                    ],
                },
                Menu {
                    title: "Image",
                    items: vec![
                        Item::new("effect.blur", "Blur…"),
                        Item::new("effect.noise", "Dust…"),
                        Item::new("effect.hsv", "Hue/Saturation…"),
                    ],
                },
                select(Vec::new()),
            ],
            Toolset::Full => vec![
                Menu {
                    title: "Edit",
                    items: vec![
                        Item::key("edit.undo", "Undo", "Mod+Z"),
                        Item::key("edit.redo", "Redo", "Mod+Shift+Z"),
                        Item::rule(),
                        Item::key("select.cut", "Cut to new layer", "Mod+Shift+J"),
                        Item::key("select.copy", "Copy to new layer", "Mod+J"),
                        Item::key("select.delete", "Clear", "Del"),
                    ],
                },
                Menu {
                    title: "Image",
                    items: vec![
                        Item::switch("image.clip", "Clip to canvas", "C", self.canvas.clip),
                        Item::rule(),
                        Item::switch("image.mirror", "Mirror", "Y", piece.mirror.on),
                        Item::switch("image.axis.0", "Mirror vertical", "", piece.mirror.axis == Axis::Vertical),
                        Item::switch("image.axis.1", "Mirror horizontal", "", piece.mirror.axis == Axis::Horizontal),
                        Item::switch("image.axis.2", "Mirror both", "", piece.mirror.axis == Axis::Both),
                        Item::key("image.mirror-duplicate", "Mirror duplicate", "Shift+Y"),
                    ],
                },
                Menu {
                    title: "Layer",
                    items: vec![
                        Item::new("adjustment.blur", "New Blur layer"),
                        Item::new("adjustment.noise", "New Dust layer"),
                        Item::new("adjustment.hsv", "New Hue/Saturation layer"),
                        Item::rule(),
                        Item::new("layer.duplicate", "Duplicate"),
                        Item::key("layer.delete", "Delete", "Del"),
                        Item::new("layer.rasterise", "Rasterise"),
                        Item::key("layer.flip-h", "Flip horizontal", "H"),
                        Item::key("layer.flip-v", "Flip vertical", "Shift+H"),
                        Item::rule(),
                        Item::key("layer.top", "Bring to front", "Mod+Shift+]"),
                        Item::key("layer.up", "Bring forward", "Mod+]"),
                        Item::key("layer.down", "Send backward", "Mod+["),
                        Item::key("layer.bottom", "Send to back", "Mod+Shift+["),
                        Item::rule(),
                        Item::key("layer.merge", "Merge down", "Mod+E"),
                        Item::key("layer.merge-visible", "Merge visible", "Mod+Shift+E"),
                        Item::new("layer.flatten", "Flatten image"),
                    ],
                },
                Menu {
                    title: "Mask",
                    items: vec![
                        Item::key("mask.add", "Add mask", "M"),
                        Item::key("mask.add-hidden", "Add hiding mask", "Shift+M"),
                        Item::new("mask.from-selection", "Replace with selection"),
                        Item::key("mask.invert", "Invert", "Mod+I"),
                        Item::new("mask.load", "Load as selection"),
                        Item::switch("mask.view", "View mask alone", "\\", piece.viewing_mask()),
                        Item::rule(),
                        Item::new("mask.apply", "Apply"),
                        Item::new("mask.toggle", "Disable or enable"),
                        Item::new("mask.delete", "Delete"),
                    ],
                },
                select(vec![
                    Item::rule(),
                    Item::new("select.all-layers", "All layers"),
                    Item::new("select.load-layer", "Load layer as selection"),
                ]),
            ],
        }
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

    /// Full's mask chip on a row: that layer's mask is what the brushes
    /// paint; again, its pixels are.
    pub fn target_row(&mut self, row: usize) -> bool {
        let count = self.canvas.piece.doc.layers.len();
        let Some(index) = count.checked_sub(row + 1) else { return false };
        if self.bench.toolset != Toolset::Full || self.canvas.stroking() {
            return false;
        }
        let piece = &mut self.canvas.piece;
        let on = piece.current() == Some(index) && piece.on_mask();
        piece.choose(index);
        piece.target_mask(!on);
        piece.view_mask(false);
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

    /// Every command a game's screen offers now: its buttons, their
    /// choices and its menus' items.
    fn offered(game: &Game) -> Vec<String> {
        let mut all = Vec::new();
        for button in game.tool_buttons().into_iter().chain(game.option_buttons()).chain(game.layer_buttons()) {
            all.extend(button.choices.into_iter().map(|choice| choice.id));
            if !button.id.is_empty() {
                all.push(button.id);
            }
        }
        for menu in game.menus() {
            all.extend(menu.items.iter().filter(|item| !item.id.is_empty()).map(|item| item.id.to_owned()));
        }
        all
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
            "tool.move tool.blur tool.noise tool.erase tool.smudge tool.warp tool.select tool.shape edit.undo edit.redo"
        );
        assert_eq!(
            bar(Toolset::Promise),
            "tool.move tool.blur tool.noise tool.erase tool.smudge tool.warp tool.select tool.shape"
        );
        assert_eq!(bar(Toolset::Minimal), "tool.move tool.erase tool.blur tool.smudge tool.select edit.undo edit.redo");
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
        assert_eq!(ids(&game.option_buttons()), ["effect.apply", "effect.cancel"]);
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
        let rows = game.layer_rows();
        assert!(rows[0].current && rows[0].mask && rows[0].on_mask && !rows[1].mask);
        // Its row's mask clicked again: the pixels are the target, and the
        // tool the Brush was taken up from comes back.
        assert!(game.target_row(0) && !game.canvas.piece.on_mask());
        assert_eq!(game.canvas.tool(), Kind::Move);
        assert!(game.command("mask.invert") && game.command("mask.apply"));
        assert!(game.canvas.piece.layer().is_some_and(|layer| layer.mask.is_none()));
        // An adjustment layer, its settings as dials, one undo step each.
        assert!(game.command("adjustment.hsv"));
        assert_eq!(layers(&game), 3);
        assert_eq!(game.layer_title(), "HUE/SATURATION LAYER");
        assert!(game.dial("effect.a", 90.0) && game.dial_released("effect.a"));
        assert_eq!(game.canvas.effect(), Some(Effect::Hsv { hue: 90.0, saturation: 0.0, lightness: 0.0 }));
        assert!(game.command("edit.undo") && game.command("edit.undo"));
        assert_eq!(layers(&game), 2);
        // The stack: rows picked (with Mod, several), hidden, duplicated,
        // merged, blended.
        assert!(game.pick_row(1, false) && game.layer_rows()[1].current);
        assert!(game.pick_row(0, true));
        assert_eq!(game.canvas.piece.selected().len(), 2);
        assert!(game.command("select.all-layers") && game.canvas.piece.selected().len() == 2);
        // The lower layer: the upper one's mask, black, was applied to it.
        assert!(game.pick_row(1, false) && game.command("select.load-layer") && game.canvas.selection().is_some());
        assert!(game.command("select.deselect"));
        assert!(game.pick_row(0, false) && game.toggle_row(0) && !game.layer_rows()[0].visible);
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
        assert!(game.option_buttons()[0].label.starts_with("Star"));
        // Every brush has its stroke's spacing, flow and dynamics.
        assert!(game.command("tool.erase") && game.dial("spacing", 25.0) && game.dial("scatter", 120.0));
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
