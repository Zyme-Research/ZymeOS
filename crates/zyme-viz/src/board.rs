//! The board: pictures on a plane with no edge, each its original pixels
//! and where and how it shows (`apps/viz.md`).
//!
//! A picture is a `.zyme` layer that's never resampled: its pixels stay as
//! they came, and its place and transform (`zyme_format::Transform`: scale,
//! turn, flip about its centre) say how it shows. So a picture scaled down
//! and up again ten times is still its full resolution, and the board
//! saves as a `.zyme` piece with nothing baked in.
//!
//! Every change to the pictures (an add, a move, a scale, a turn, a flip, a
//! reorder, a delete) is one undo step: the whole list before it, which
//! costs little since the pixels are shared (`Rc<Source>`), with the
//! board's look ([`Look`]: its background and grid), whose changes are
//! steps too. The selection isn't a step. Gestures (a drag of the pictures, a handle, the turn zone,
//! a band) start at a press, follow the pointer and end at the release, as
//! the canvas apps' do (`core/app-feel.md` §3.2).
//!
//! Plain Rust over Slint's images: no window, so it's all testable.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use zyme_canvas::Arrange;
use zyme_canvas::canvas::HANDLE_REACH;
use zyme_canvas::transform::{self as quad, Quad, SNAP_DEGREES, TURN_REACH};
use zyme_format::{Blend, Document, Layer, RgbaImage, Transform};

use crate::camera::Camera;
use crate::look::Look;

/// Board points: board pixels, from the board's origin.
pub type Point = (f64, f64);

/// Four corners on the board, a picture's top left, top right, bottom right
/// and bottom left (its own, so a flipped picture's run the other way).
pub type Corners = [Point; 4];

/// The least and most a picture is scaled to by a handle.
const LEAST_SCALE: f64 = 0.002;
const MOST_SCALE: f64 = 256.0;

/// Pictures arriving together (a drop, a paste) cascade this far down and
/// right of each other, in screen pixels, as Z's drops do.
const CASCADE: f64 = 36.0;

/// A picture arriving shows at its own size unless that's more than this
/// much of the view's shorter side, when it's scaled down to it (its pixels
/// stay whole).
const ARRIVING: f64 = 0.6;

/// A picture's pixels, shared by every undo step that shows it.
pub struct Source {
    /// The `.zyme` layer: pixels (and the chunk holding them, once saved),
    /// name, lineage, and whatever else a piece opened from elsewhere gave
    /// it (blend, opacity, HSL, mask), kept as it came. Its place and
    /// transform are the picture's, written in at a save.
    layer: RefCell<Layer>,
    /// The pixels as Slint shows them, at full size and then each half of
    /// the one before, made as a zoom first needs them: Qt draws a picture
    /// shrunk far from its full size slowly and aliased, so the nearest
    /// level at or above the size on screen is drawn instead.
    levels: RefCell<Vec<Image>>,
    size: (u32, u32),
}

impl Source {
    fn new(layer: Layer) -> Rc<Source> {
        let size = layer.pixels().dimensions();
        Rc::new(Source { layer: RefCell::new(layer), levels: RefCell::new(Vec::new()), size })
    }

    fn opacity(&self) -> f32 {
        self.layer.borrow().props.opacity.clamp(0.0, 1.0)
    }

    fn visible(&self) -> bool {
        self.layer.borrow().props.visible
    }

    /// The pixels to draw `wide` device pixels across: the smallest level
    /// still at least that wide.
    pub fn image(&self, wide: f32) -> Image {
        let mut levels = self.levels.borrow_mut();
        if levels.is_empty() {
            let shown = self.layer.borrow().shown().into_owned();
            let (width, height) = shown.dimensions();
            levels.push(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(shown.as_raw(), width, height)));
        }
        let mut level = 0;
        let mut width = self.size.0 as f32;
        while width / 2.0 >= wide.max(1.0) && (self.size.0 >> (level + 1)) > 0 && (self.size.1 >> (level + 1)) > 0 {
            width /= 2.0;
            level += 1;
        }
        while levels.len() <= level {
            let halved = levels.last().and_then(Image::to_rgba8).map(|pixels| halve(&pixels));
            match halved {
                Some(halved) => levels.push(Image::from_rgba8(halved)),
                None => break,
            }
        }
        levels[level.min(levels.len() - 1)].clone()
    }
}

/// Each 2 × 2 block averaged into one pixel, premultiplied so clear pixels
/// don't darken an edge (an odd last row or column averages what it has).
fn halve(pixels: &SharedPixelBuffer<Rgba8Pixel>) -> SharedPixelBuffer<Rgba8Pixel> {
    let (width, height) = (pixels.width(), pixels.height());
    let (half_w, half_h) = (width.div_ceil(2), height.div_ceil(2));
    let mut halved = SharedPixelBuffer::<Rgba8Pixel>::new(half_w, half_h);
    let source = pixels.as_slice();
    let out = halved.make_mut_slice();
    for y in 0..half_h {
        for x in 0..half_w {
            let (mut alpha, mut colour, mut count) = (0u32, [0u32; 3], 0u32);
            for sy in y * 2..(y * 2 + 2).min(height) {
                for sx in x * 2..(x * 2 + 2).min(width) {
                    let p = source[(sy * width + sx) as usize];
                    let a = u32::from(p.a);
                    alpha += a;
                    colour[0] += a * u32::from(p.r);
                    colour[1] += a * u32::from(p.g);
                    colour[2] += a * u32::from(p.b);
                    count += 1;
                }
            }
            let pixel = &mut out[(y * half_w + x) as usize];
            if alpha > 0 {
                let [r, g, b] = colour.map(|sum| ((sum + alpha / 2) / alpha) as u8);
                *pixel = Rgba8Pixel { r, g, b, a: ((alpha + count / 2) / count) as u8 };
            }
        }
    }
    halved
}

/// A picture on the board: its pixels, where their corner is, and how they
/// show about their centre.
#[derive(Clone)]
pub struct Picture {
    /// The same picture's id in every undo step, so a selection outlives an
    /// undo.
    pub id: u64,
    pub source: Rc<Source>,
    pub x: i32,
    pub y: i32,
    pub transform: Transform,
}

impl Picture {
    pub fn size(&self) -> (u32, u32) {
        self.source.size
    }

    /// Where its own corners land on the board.
    pub fn corners(&self) -> Corners {
        self.transform.corners((self.x, self.y), self.size())
    }

    /// Its middle on the board, which a scale, turn or flip keeps.
    pub fn centre(&self) -> Point {
        let (w, h) = self.size();
        (f64::from(self.x) + f64::from(w) / 2.0, f64::from(self.y) + f64::from(h) / 2.0)
    }

    /// Moves it so its middle is (about: the corner is a whole pixel) at
    /// `centre`.
    fn set_centre(&mut self, (cx, cy): Point) {
        let (w, h) = self.size();
        self.x = (cx - f64::from(w) / 2.0).round() as i32;
        self.y = (cy - f64::from(h) / 2.0).round() as i32;
    }

    /// The board point is on it.
    fn contains(&self, point: Point) -> bool {
        let (u, v) = self.transform.to_layer((self.x, self.y), self.size()).apply(point);
        let (w, h) = self.size();
        (0.0..=f64::from(w)).contains(&u) && (0.0..=f64::from(h)).contains(&v)
    }

    fn shown(&self) -> bool {
        self.source.visible()
    }

    /// Its place and transform are another's (the pixels are the same).
    fn same_as(&self, other: &Picture) -> bool {
        (self.id, self.x, self.y, self.transform) == (other.id, other.x, other.y, other.transform)
    }
}

/// A picture read for the board, before it's placed.
pub struct Incoming {
    pub name: String,
    /// Where it came from: the file's path, for its layer's lineage.
    pub derived_from: Option<String>,
    pub pixels: RgbaImage,
}

/// The pointer over the board, as the window shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Default,
    /// Over a picture: a drag moves it.
    Move,
    /// Over a corner handle, by which diagonal it runs on screen.
    ResizeDown,
    ResizeUp,
    /// Just outside a corner: a drag turns.
    Turn,
    /// Space held: a drag pans.
    Grab,
    Grabbing,
}

impl Cursor {
    /// Its number in the window's `cursor` property.
    pub fn index(self) -> i32 {
        self as i32
    }
}

/// What a press started, until its release.
enum Gesture {
    Pan {
        press: (f32, f32),
        origin: (f32, f32),
    },
    /// The selected pictures follow the pointer from `press`.
    Move {
        press: Point,
        before: Vec<Picture>,
    },
    /// A corner of the frame: from the grabbed corner's start (`from`), the
    /// opposite one (`anchor`) staying put.
    Scale {
        anchor: Point,
        from: Point,
        single: bool,
        before: Vec<Picture>,
    },
    /// The turn zone: round the frame's centre from `press`.
    Turn {
        centre: Point,
        press: Point,
        single: bool,
        before: Vec<Picture>,
    },
    /// A band from `from` to `to`, selecting what it touches, added to
    /// `base`.
    Band {
        from: Point,
        to: Point,
        base: HashSet<u64>,
    },
}

/// The keys held with a press.
#[derive(Debug, Default, Clone, Copy)]
pub struct Held {
    pub shift: bool,
    /// Ctrl, or Cmd on macOS.
    pub command: bool,
}

/// The board as it was before a step (or after one undone): its pictures
/// and its look.
struct Step {
    pictures: Vec<Picture>,
    look: Look,
}

pub struct Board {
    /// Bottom to top.
    pub pictures: Vec<Picture>,
    /// Its background and grid, saved with it.
    look: Look,
    pub selected: HashSet<u64>,
    pub camera: Camera,
    gesture: Option<Gesture>,
    /// The board before each step, the latest last, and the steps undone.
    history: Vec<Step>,
    future: Vec<Step>,
    /// Something changed since it was saved or opened.
    pub unsaved: bool,
    next_id: u64,
}

impl Default for Board {
    fn default() -> Self {
        Board {
            pictures: Vec::new(),
            look: Look::default(),
            selected: HashSet::new(),
            camera: Camera::default(),
            gesture: None,
            history: Vec::new(),
            future: Vec::new(),
            unsaved: false,
            next_id: 1,
        }
    }
}

impl Board {
    /// A fresh board in the same view.
    pub fn clear(&mut self) {
        let view = self.camera.view();
        *self = Board::default();
        self.camera.set_view(view.0, view.1);
        self.camera.fit(None);
    }

    /// Opens a `.zyme` piece as the board: each layer a picture, where it
    /// was and as it showed, the view framing them, the board's look as it
    /// was left. An adjustment layer (zyme-format's [132]) has no picture
    /// to show and is left out.
    pub fn open(&mut self, doc: Document) {
        self.clear();
        self.look = Look::read(doc.board.as_ref());
        for layer in doc.layers.into_iter().filter(|layer| !layer.is_adjustment()) {
            let (x, y, transform) = (layer.props.x, layer.props.y, layer.props.transform);
            let id = self.fresh_id();
            self.pictures.push(Picture { id, source: Source::new(layer), x, y, transform });
        }
        self.fit();
    }

    /// Opens a `.zyme` that isn't a board (a Z or Promise piece, read flat
    /// by [`crate::incoming::read_board`]) as one picture on a new board,
    /// at its own size, the view framing it. Nothing to undo, and nothing
    /// unsaved: the piece is still where it was.
    pub fn open_piece(&mut self, piece: Incoming) {
        let mut doc = Document::new(piece.pixels.width(), piece.pixels.height());
        let mut layer = Layer::new(piece.name, piece.pixels);
        layer.props.derived_from = piece.derived_from;
        doc.layers.push(layer);
        self.open(doc);
    }

    fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// The `0` key: the view frames every picture.
    pub fn fit(&mut self) {
        let bounds = self.bounds().map(|[x0, y0, x1, y1]| [x0 as f64, y0 as f64, x1 as f64, y1 as f64]);
        self.camera.fit(bounds);
    }

    /// The board pixels the pictures cover, together: a saved board's
    /// canvas. `None` with none.
    pub fn bounds(&self) -> Option<[i64; 4]> {
        self.pictures
            .iter()
            .map(|picture| picture.transform.extent((picture.x, picture.y), picture.size()))
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    }

    /// The board as a `.zyme` document, handed to `with` (to save it): a
    /// canvas the size of the pictures' bounds, each picture a layer, its
    /// pixels as they came and its place and transform as they are, the
    /// bounds' corner the canvas's origin. The layers are lent, not copied,
    /// and come back after (with the chunks a save gave them, so the next
    /// save in place writes only new pictures).
    pub fn with_document<R>(&self, with: impl FnOnce(&mut Document) -> R) -> R {
        let [x0, y0, x1, y1] = self.bounds().unwrap_or([0, 0, 1, 1]);
        let size = |from: i64, to: i64| u32::try_from(to - from).unwrap_or(u32::MAX).max(1);
        let mut doc = Document::new(size(x0, x1), size(y0, y1));
        // Always written, `{}` at the default look: the mark that tells a
        // board from a piece ([`is_board`]).
        doc.board = Some(self.look.written().unwrap_or_default());
        for picture in &self.pictures {
            let mut layer = picture.source.layer.replace(Layer::new(String::new(), RgbaImage::new(0, 0)));
            layer.props.x = i32::try_from(i64::from(picture.x) - x0).unwrap_or(i32::MAX);
            layer.props.y = i32::try_from(i64::from(picture.y) - y0).unwrap_or(i32::MAX);
            layer.props.transform = picture.transform;
            doc.layers.push(layer);
        }
        let result = with(&mut doc);
        for (picture, layer) in self.pictures.iter().zip(doc.layers) {
            picture.source.layer.replace(layer);
        }
        result
    }

    /// Pictures arriving at `at` on the board (a drop's point, the cursor
    /// for a paste, the view's middle for an import): the first centred
    /// there, each next one cascading down and right, each at its own size
    /// or scaled down to fit the view, on top, and selected. One undo step.
    /// How many landed.
    pub fn add(&mut self, incoming: Vec<Incoming>, at: Point) -> usize {
        if incoming.is_empty() {
            return 0;
        }
        let before = self.pictures.clone();
        let zoom = f64::from(self.camera.zoom());
        let (vw, vh) = self.camera.view();
        let room = if vw > 0.0 && vh > 0.0 { ARRIVING * f64::from(vw.min(vh)) / zoom } else { f64::INFINITY };
        self.selected.clear();
        let count = incoming.len();
        for (i, picture) in incoming.into_iter().enumerate() {
            let mut layer = Layer::new(picture.name, picture.pixels);
            layer.props.derived_from = picture.derived_from;
            let (w, h) = layer.pixels().dimensions();
            let scale = (room / f64::from(w.max(h).max(1))).min(1.0);
            let transform = Transform { scale: scale as f32, ..Transform::IDENTITY };
            let id = self.fresh_id();
            let mut placed = Picture { id, source: Source::new(layer), x: 0, y: 0, transform };
            let step = CASCADE / zoom * i as f64;
            placed.set_centre((at.0 + step, at.1 + step));
            self.selected.insert(id);
            self.pictures.push(placed);
        }
        self.step(before);
        count
    }

    /// `before` was the pictures before a change: it's an undo step.
    fn step(&mut self, before: Vec<Picture>) {
        self.history.push(Step { pictures: before, look: self.look });
        self.future.clear();
        self.unsaved = true;
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// The board's look changed (File ▸ Board settings…): one undo step,
    /// if it's a change.
    pub fn set_look(&mut self, look: Look) -> bool {
        if look == self.look {
            return false;
        }
        self.end_gesture();
        let before = Step { pictures: self.pictures.clone(), look: std::mem::replace(&mut self.look, look) };
        self.history.push(before);
        self.future.clear();
        self.unsaved = true;
        true
    }

    /// The board now, for the other list, as `to` takes its place.
    fn swap(&mut self, to: Step) -> Step {
        Step {
            pictures: std::mem::replace(&mut self.pictures, to.pictures),
            look: std::mem::replace(&mut self.look, to.look),
        }
    }

    /// Runs `change` on the pictures; if it changed them, that's one step.
    fn edit(&mut self, change: impl FnOnce(&mut Board)) -> bool {
        let before = self.pictures.clone();
        change(self);
        let changed =
            before.len() != self.pictures.len() || before.iter().zip(&self.pictures).any(|(a, b)| !a.same_as(b));
        if changed {
            self.step(before);
        }
        changed
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        self.end_gesture();
        let Some(before) = self.history.pop() else { return false };
        let now = self.swap(before);
        self.future.push(now);
        self.keep_selection();
        self.unsaved = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.end_gesture();
        let Some(after) = self.future.pop() else { return false };
        let now = self.swap(after);
        self.history.push(now);
        self.keep_selection();
        self.unsaved = true;
        true
    }

    /// The selection, less what's no longer on the board.
    fn keep_selection(&mut self) {
        let here: HashSet<u64> = self.pictures.iter().map(|picture| picture.id).collect();
        self.selected.retain(|id| here.contains(id));
    }

    pub fn has_selection(&self) -> bool {
        !self.selected.is_empty()
    }

    pub fn select_all(&mut self) -> bool {
        let all: HashSet<u64> = self.pictures.iter().filter(|p| p.shown()).map(|p| p.id).collect();
        let changed = all != self.selected;
        self.selected = all;
        changed
    }

    pub fn deselect(&mut self) -> bool {
        let changed = !self.selected.is_empty();
        self.selected.clear();
        changed
    }

    /// Delete: the selected pictures go. One step.
    pub fn delete(&mut self) -> bool {
        let selected = std::mem::take(&mut self.selected);
        self.edit(|board| board.pictures.retain(|picture| !selected.contains(&picture.id)))
    }

    /// H (`across`) or Shift + H: each selected picture mirrored left for
    /// right (or top for bottom) on screen, in place. A turned picture
    /// mirrors as it shows, so its turn reverses. One step.
    pub fn flip(&mut self, across: bool) -> bool {
        let selected = self.selected.clone();
        self.edit(|board| {
            for picture in board.pictures.iter_mut().filter(|picture| selected.contains(&picture.id)) {
                let transform = &mut picture.transform;
                if across {
                    transform.flip_x = !transform.flip_x;
                } else {
                    transform.flip_y = !transform.flip_y;
                }
                transform.rotation = upright(-transform.rotation);
            }
        })
    }

    /// Mod + ] and Mod + [ (with Shift, to the front and back): the
    /// selected pictures up or down the stack, as Z's layers move. One step.
    pub fn arrange(&mut self, arrange: Arrange) -> bool {
        let selected = self.selected.clone();
        let picked = |picture: &Picture| selected.contains(&picture.id);
        self.edit(|board| {
            let pictures = &mut board.pictures;
            match arrange {
                Arrange::Up => {
                    for i in (0..pictures.len().saturating_sub(1)).rev() {
                        if picked(&pictures[i]) && !picked(&pictures[i + 1]) {
                            pictures.swap(i, i + 1);
                        }
                    }
                }
                Arrange::Down => {
                    for i in 1..pictures.len() {
                        if picked(&pictures[i]) && !picked(&pictures[i - 1]) {
                            pictures.swap(i, i - 1);
                        }
                    }
                }
                Arrange::Top | Arrange::Bottom => {
                    let (mut chosen, rest): (Vec<Picture>, Vec<Picture>) = pictures.drain(..).partition(picked);
                    if arrange == Arrange::Top {
                        pictures.extend(rest);
                        pictures.append(&mut chosen);
                    } else {
                        pictures.append(&mut chosen);
                        pictures.extend(rest);
                    }
                }
            }
        })
    }

    /// The topmost shown picture under the board point.
    fn picture_at(&self, point: Point) -> Option<usize> {
        self.pictures.iter().rposition(|picture| picture.shown() && picture.contains(point))
    }

    /// The selected pictures' indices, bottom to top.
    fn chosen(&self) -> Vec<usize> {
        (0..self.pictures.len()).filter(|&i| self.selected.contains(&self.pictures[i].id)).collect()
    }

    /// The handles' frame on the board: one picture's own corners, or for
    /// several the box round them all (upright); whether it's one.
    pub fn frame(&self) -> Option<(Corners, bool)> {
        let chosen = self.chosen();
        match chosen.as_slice() {
            [] => None,
            [one] => Some((self.pictures[*one].corners(), true)),
            many => {
                let corners = many.iter().flat_map(|&i| self.pictures[i].corners());
                let (x0, y0, x1, y1) = corners
                    .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |(x0, y0, x1, y1), (x, y)| {
                        (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
                    });
                Some(([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], false))
            }
        }
    }

    /// The frame on screen.
    fn screen_frame(&self) -> Option<(Quad, bool)> {
        self.frame().map(|(corners, single)| (corners.map(|point| self.camera.to_screen(point)), single))
    }

    /// What a press at the screen point would take, for the cursor.
    pub fn cursor(&self, at: (f32, f32), hand: bool) -> Cursor {
        if matches!(self.gesture, Some(Gesture::Pan { .. })) {
            return Cursor::Grabbing;
        }
        if hand {
            return Cursor::Grab;
        }
        match &self.gesture {
            Some(Gesture::Turn { .. }) => return Cursor::Turn,
            Some(Gesture::Move { .. }) => return Cursor::Move,
            Some(Gesture::Scale { anchor, .. }) => {
                let anchor = self.camera.to_screen(*anchor);
                return resize_cursor((at.0 - anchor.0, at.1 - anchor.1));
            }
            _ => {}
        }
        if let Some((frame, _)) = self.screen_frame() {
            if let Some(corner) = quad::corner_at(&frame, at.0, at.1, HANDLE_REACH) {
                let centre = quad::centre(&frame);
                return resize_cursor((frame[corner].0 - centre.0, frame[corner].1 - centre.1));
            }
            if quad::turns_at(&frame, at.0, at.1, TURN_REACH) {
                return Cursor::Turn;
            }
        }
        if self.picture_at(self.camera.to_board(at)).is_some() { Cursor::Move } else { Cursor::Default }
    }

    /// A press at the screen point: with the hand (Space, or the middle
    /// button) a pan; else a frame's corner scales and just outside one
    /// turns; a picture is chosen (Shift or Mod adds it, or takes it out
    /// if it's in) and the selection moves with the drag; empty board
    /// starts a band (Shift or Mod adds to the selection, else it's
    /// replaced). True if the window should show it.
    pub fn press(&mut self, at: (f32, f32), held: Held, hand: bool) -> bool {
        self.end_gesture();
        if hand {
            self.gesture = Some(Gesture::Pan { press: at, origin: self.camera.origin() });
            return true;
        }
        let point = self.camera.to_board(at);
        if let Some((frame, single)) = self.screen_frame() {
            if let Some(corner) = quad::corner_at(&frame, at.0, at.1, HANDLE_REACH) {
                let board = self.frame().map(|(corners, _)| corners).unwrap_or_default();
                let (anchor, from) = (board[(corner + 2) % 4], board[corner]);
                self.gesture = Some(Gesture::Scale { anchor, from, single, before: self.pictures.clone() });
                return true;
            }
            if quad::turns_at(&frame, at.0, at.1, TURN_REACH) {
                let centre = quad::centre(&frame);
                let centre = self.camera.to_board(centre);
                self.gesture = Some(Gesture::Turn { centre, press: point, single, before: self.pictures.clone() });
                return true;
            }
        }
        let adding = held.shift || held.command;
        match self.picture_at(point) {
            Some(i) => {
                let id = self.pictures[i].id;
                if adding && self.selected.contains(&id) {
                    self.selected.remove(&id);
                    return true;
                }
                if !adding && !self.selected.contains(&id) {
                    self.selected.clear();
                }
                self.selected.insert(id);
                self.gesture = Some(Gesture::Move { press: point, before: self.pictures.clone() });
            }
            None => {
                let base = if adding { self.selected.clone() } else { HashSet::new() };
                self.selected = base.clone();
                self.gesture = Some(Gesture::Band { from: point, to: point, base });
            }
        }
        true
    }

    /// The pointer moved to the screen point while pressed; `shift` is held
    /// now (it snaps a turn to 15°, and frees a scale's aspect). True if
    /// the window should show it.
    pub fn drag(&mut self, at: (f32, f32), shift: bool) -> bool {
        let point = self.camera.to_board(at);
        let chosen = self.chosen();
        let Some(gesture) = &mut self.gesture else { return false };
        match gesture {
            Gesture::Pan { press, origin } => {
                let (press, origin) = (*press, *origin);
                self.camera.pan(origin, at.0 - press.0, at.1 - press.1);
            }
            Gesture::Move { press, before } => {
                let (dx, dy) = ((point.0 - press.0).round() as i32, (point.1 - press.1).round() as i32);
                for &i in &chosen {
                    self.pictures[i].x = before[i].x + dx;
                    self.pictures[i].y = before[i].y + dy;
                }
            }
            Gesture::Scale { anchor, from, single, before } => {
                let (anchor, from) = (*anchor, *from);
                if *single && let [i] = chosen.as_slice() {
                    self.pictures[*i] = scaled(&before[*i], anchor, from, point, !shift);
                } else {
                    let along = (from.0 - anchor.0, from.1 - anchor.1);
                    let length = (along.0 * along.0 + along.1 * along.1).max(f64::EPSILON);
                    let k = ((point.0 - anchor.0) * along.0 + (point.1 - anchor.1) * along.1) / length;
                    for &i in &chosen {
                        let start = &before[i];
                        let (sx, sy) = start.transform.scales();
                        let k = k.clamp(LEAST_SCALE / sx.min(sy), MOST_SCALE / sx.max(sy));
                        let mut picture = start.clone();
                        set_scales(&mut picture.transform, sx * k, sy * k);
                        let centre = start.centre();
                        picture
                            .set_centre((anchor.0 + (centre.0 - anchor.0) * k, anchor.1 + (centre.1 - anchor.1) * k));
                        self.pictures[i] = picture;
                    }
                }
            }
            Gesture::Turn { centre, press, single, before } => {
                let centre = *centre;
                let angle = |(x, y): Point| (y - centre.1).atan2(x - centre.0).to_degrees();
                let mut delta = angle(point) - angle(*press);
                let snap = f64::from(SNAP_DEGREES);
                if shift
                    && *single
                    && let [i] = chosen.as_slice()
                {
                    let rotation = f64::from(before[*i].transform.rotation);
                    delta = ((rotation + delta) / snap).round() * snap - rotation;
                } else if shift {
                    delta = (delta / snap).round() * snap;
                }
                let (sin, cos) = delta.to_radians().sin_cos();
                for &i in &chosen {
                    let start = &before[i];
                    let mut picture = start.clone();
                    let (dx, dy) = (start.centre().0 - centre.0, start.centre().1 - centre.1);
                    picture.set_centre((centre.0 + dx * cos - dy * sin, centre.1 + dx * sin + dy * cos));
                    picture.transform.rotation = upright(start.transform.rotation + delta as f32);
                    self.pictures[i] = picture;
                }
            }
            Gesture::Band { from, to, base } => {
                *to = point;
                let rect = [from.0.min(to.0), from.1.min(to.1), from.0.max(to.0), from.1.max(to.1)];
                let mut selected = base.clone();
                selected
                    .extend(self.pictures.iter().filter(|p| p.shown() && overlaps(&p.corners(), rect)).map(|p| p.id));
                self.selected = selected;
            }
        }
        true
    }

    /// The press let go: a gesture that changed the pictures is one step.
    pub fn release(&mut self) -> bool {
        let shown = self.gesture.is_some();
        self.end_gesture();
        shown
    }

    /// Ends a gesture under way, keeping what it did.
    fn end_gesture(&mut self) {
        let before = match self.gesture.take() {
            Some(Gesture::Move { before, .. } | Gesture::Scale { before, .. } | Gesture::Turn { before, .. }) => before,
            _ => return,
        };
        if before.iter().zip(&self.pictures).any(|(a, b)| !a.same_as(b)) {
            self.step(before);
        }
    }

    /// Esc while pressed: the gesture is undone as if it never was. True if
    /// one was under way.
    pub fn cancel(&mut self) -> bool {
        match self.gesture.take() {
            Some(Gesture::Move { before, .. } | Gesture::Scale { before, .. } | Gesture::Turn { before, .. }) => {
                self.pictures = before;
                true
            }
            Some(Gesture::Pan { origin, .. }) => {
                self.camera.pan(origin, 0.0, 0.0);
                true
            }
            Some(Gesture::Band { base, .. }) => {
                self.selected = base;
                true
            }
            None => false,
        }
    }

    pub fn pressing(&self) -> bool {
        self.gesture.is_some()
    }

    /// The band being drawn, on the board, if one is.
    pub fn band(&self) -> Option<[Point; 2]> {
        match &self.gesture {
            Some(Gesture::Band { from, to, .. }) => Some([*from, *to]),
            _ => None,
        }
    }

    /// The shown pictures, bottom to top, with their indices.
    pub fn shown(&self) -> impl Iterator<Item = (usize, &Picture)> {
        self.pictures.iter().enumerate().filter(|(_, picture)| picture.shown())
    }

    pub fn opacity(picture: &Picture) -> f32 {
        picture.source.opacity()
    }
}

/// `start` scaled by dragging its corner `from` to `point`, the opposite
/// corner `anchor` held. Keeping its aspect, by how far along the diagonal
/// the pointer is; without (Shift), each side to the pointer, in the
/// picture's own (turned) axes.
fn scaled(start: &Picture, anchor: Point, from: Point, point: Point, keep: bool) -> Picture {
    let mut picture = start.clone();
    let (sx, sy) = start.transform.scales();
    let (w, h) = (f64::from(start.size().0), f64::from(start.size().1));
    let (sin, cos) = f64::from(start.transform.rotation).to_radians().sin_cos();
    let (across, down) = ((cos, sin), (-sin, cos));
    let dot = |a: Point, b: Point| a.0 * b.0 + a.1 * b.1;
    let start_diagonal = (from.0 - anchor.0, from.1 - anchor.1);
    let pointer = (point.0 - anchor.0, point.1 - anchor.1);
    let (new_sx, new_sy) = if keep {
        let k = dot(pointer, start_diagonal) / dot(start_diagonal, start_diagonal).max(f64::EPSILON);
        let k = k.clamp(LEAST_SCALE / sx.min(sy), MOST_SCALE / sx.max(sy));
        (sx * k, sy * k)
    } else {
        let fit = |length: f64, side: f64| (length.abs() / side).clamp(LEAST_SCALE, MOST_SCALE);
        (fit(dot(pointer, across), w), fit(dot(pointer, down), h))
    };
    set_scales(&mut picture.transform, new_sx, new_sy);
    // The new corner, the same way round from the anchor as the old.
    let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
    let (side_x, side_y) =
        (sign(dot(start_diagonal, across)) * w * new_sx, sign(dot(start_diagonal, down)) * h * new_sy);
    let corner = (anchor.0 + across.0 * side_x + down.0 * side_y, anchor.1 + across.1 * side_x + down.1 * side_y);
    picture.set_centre(((anchor.0 + corner.0) / 2.0, (anchor.1 + corner.1) / 2.0));
    picture
}

/// Sets a transform's scales, the vertical left out when it's the same.
fn set_scales(transform: &mut Transform, sx: f64, sy: f64) {
    transform.scale = sx as f32;
    transform.scale_y = (transform.scale != sy as f32).then_some(sy as f32);
}

/// An angle in degrees as −180 up to 180.
fn upright(degrees: f32) -> f32 {
    let turned = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    if turned == 0.0 { 0.0 } else { turned }
}

/// The resize cursor along a diagonal running (`dx`, `dy`) on screen.
fn resize_cursor((dx, dy): (f32, f32)) -> Cursor {
    if dx * dy >= 0.0 { Cursor::ResizeDown } else { Cursor::ResizeUp }
}

/// Whether a `.zyme` read is a Viz board, whose layers are its pictures,
/// rather than a piece, which Viz shows as one flat picture of its canvas.
/// A board Viz saves carries `board` in its manifest (`{}` at the default
/// look). One saved before that mark is told by the shape Viz writes: only
/// placed pictures (layers of pixels, shown, whole, `normal`, unmasked and
/// unadjusted), whose bounds together are exactly the canvas, since Viz's
/// canvas is its pictures' bounds. A piece's layers rarely fill its canvas
/// to the pixel and no further; one that does, plain, shows the same either
/// way. An empty one is an empty board.
pub fn is_board(doc: &Document) -> bool {
    if doc.board.is_some() {
        return true;
    }
    let placed = |layer: &Layer| {
        let props = &layer.props;
        !layer.is_adjustment()
            && layer.mask.is_none()
            && props.visible
            && props.opacity >= 1.0
            && props.blend == Blend::Normal
            && props.adjust.is_none()
    };
    if !doc.layers.iter().all(placed) {
        return false;
    }
    let bounds = doc
        .layers
        .iter()
        .map(Layer::extent)
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    bounds.is_none_or(|bounds| bounds == [0, 0, i64::from(doc.width), i64::from(doc.height)])
}

/// The picture's corners and the upright rectangle `[x0, y0, x1, y1]`
/// overlap (separating axes: the rectangle's two and the picture's two).
fn overlaps(corners: &Corners, rect: [f64; 4]) -> bool {
    let box_corners = [(rect[0], rect[1]), (rect[2], rect[1]), (rect[2], rect[3]), (rect[0], rect[3])];
    let edge = |a: Point, b: Point| (b.1 - a.1, a.0 - b.0);
    let axes = [(1.0, 0.0), (0.0, 1.0), edge(corners[0], corners[1]), edge(corners[1], corners[2])];
    axes.iter().all(|&(ax, ay)| {
        let project = |points: &[Point]| {
            points.iter().map(|p| p.0 * ax + p.1 * ay).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        let (a, b) = (project(corners), project(&box_corners));
        a.0 <= b.1 && b.0 <= a.1
    })
}

#[cfg(test)]
mod tests {
    use zyme_format::BoardLook;

    use super::*;
    use crate::look::Grid;

    fn incoming(name: &str, width: u32, height: u32) -> Incoming {
        let pixels = RgbaImage::from_pixel(width, height, image::Rgba([90, 140, 200, 255]));
        Incoming { name: name.to_owned(), derived_from: Some(format!("/pictures/{name}.png")), pixels }
    }

    /// A board in a 1000 × 800 view at 100%, the origin in the middle.
    fn board() -> Board {
        let mut board = Board::default();
        board.camera.set_view(1000.0, 800.0);
        board.camera.fit(None);
        board
    }

    fn screen(board: &Board, point: Point) -> (f32, f32) {
        board.camera.to_screen(point)
    }

    #[test]
    fn a_piece_s_adjustment_layers_are_left_out() {
        let mut doc = Document::new(20, 10);
        doc.layers.push(Layer::new("a", RgbaImage::from_pixel(20, 10, image::Rgba([1, 2, 3, 255]))));
        doc.layers.push(Layer::adjustment("blur", zyme_format::Effect::Blur { radius: 4.0 }, 20, 10));
        let mut board = board();
        board.open(doc);
        assert_eq!(board.pictures.len(), 1);
        assert_eq!(board.bounds(), Some([0, 0, 20, 10]));
    }

    #[test]
    fn boards_are_told_from_pieces() {
        let layer = |x: i32, y: i32, width: u32, height: u32| {
            let mut layer = Layer::new("a", RgbaImage::new(width, height));
            (layer.props.x, layer.props.y) = (x, y);
            layer
        };
        // Viz's shape: placed pictures whose bounds are the canvas.
        let mut old = Document::new(50, 40);
        old.layers.push(layer(0, 0, 30, 20));
        let mut turned = layer(10, 10, 40, 30);
        turned.props.transform = Transform { scale: 0.5, ..Transform::IDENTITY };
        old.layers.push(turned);
        old.layers[1].props.x = 0;
        let [.., x1, y1] = old.layers[1].extent();
        old.layers[1].props.x = 50 - i32::try_from(x1).expect("x");
        old.layers[1].props.y += 40 - i32::try_from(y1).expect("y");
        assert!(is_board(&old), "an old board, by its shape");
        assert!(is_board(&Document::new(1, 1)), "an empty board");
        // A piece's layers hanging past its canvas, or not reaching its edge.
        let mut past = Document::new(40, 30);
        past.layers.extend([layer(0, 0, 40, 30), layer(25, 10, 30, 30)]);
        assert!(!is_board(&past));
        let mut inside = Document::new(40, 30);
        inside.layers.push(layer(5, 5, 10, 10));
        assert!(!is_board(&inside));
        // Filling it, but a layer no picture on a board has: multiplied.
        let mut blended = Document::new(40, 30);
        blended.layers.push(layer(0, 0, 40, 30));
        blended.layers[0].props.blend = Blend::Multiply;
        assert!(!is_board(&blended));
        // Marked, whatever its shape.
        past.board = Some(BoardLook::default());
        assert!(is_board(&past));
    }

    #[test]
    fn a_piece_opens_as_one_picture_at_its_own_size() {
        let mut board = board();
        board.open_piece(incoming("study", 4000, 1000));
        assert_eq!(board.pictures.len(), 1);
        assert_eq!(board.pictures[0].transform, Transform::IDENTITY, "not scaled to the view");
        assert_eq!(board.bounds(), Some([0, 0, 4000, 1000]));
        assert!(!board.unsaved && !board.can_undo());
    }

    #[test]
    fn arriving_pictures_cascade_from_the_point_and_are_selected() {
        let mut board = board();
        assert_eq!(board.add(vec![incoming("a", 100, 50), incoming("b", 40, 40)], (10.0, 20.0)), 2);
        assert_eq!(board.pictures[0].centre(), (10.0, 20.0));
        assert_eq!(board.pictures[1].centre(), (10.0 + CASCADE, 20.0 + CASCADE));
        assert_eq!(board.selected.len(), 2);
        assert!(board.can_undo() && board.unsaved);
        // Too big for the view: scaled to 60% of its shorter side, pixels whole.
        board.add(vec![incoming("huge", 4000, 1000)], (0.0, 0.0));
        let huge = &board.pictures[2];
        assert_eq!(huge.size(), (4000, 1000));
        assert!((huge.transform.scale - 0.12).abs() < 1e-6);
        assert_eq!(board.selected.len(), 1);
        assert!(board.undo());
        assert_eq!(board.pictures.len(), 2);
        assert!(board.selected.is_empty(), "the undone picture's selection goes with it");
    }

    #[test]
    fn a_click_selects_and_a_drag_moves_as_one_step() {
        let mut board = board();
        board.add(vec![incoming("a", 100, 100)], (0.0, 0.0));
        board.add(vec![incoming("b", 100, 100)], (300.0, 0.0));
        let steps = board.history.len();
        board.press(screen(&board, (0.0, 0.0)), Held::default(), false);
        assert_eq!(board.selected, HashSet::from([board.pictures[0].id]));
        board.drag(screen(&board, (25.0, -10.0)), false);
        board.drag(screen(&board, (50.0, 30.0)), false);
        board.release();
        assert_eq!(board.pictures[0].centre(), (50.0, 30.0));
        assert_eq!(board.history.len(), steps + 1, "one step for the whole drag");
        // Shift adds the other, then takes it out again.
        board.press(screen(&board, (300.0, 0.0)), Held { shift: true, command: false }, false);
        board.release();
        assert_eq!(board.selected.len(), 2);
        board.press(screen(&board, (300.0, 0.0)), Held { shift: false, command: true }, false);
        board.release();
        assert_eq!(board.selected.len(), 1);
        // A click that doesn't move is no step.
        board.press(screen(&board, (50.0, 30.0)), Held::default(), false);
        board.release();
        assert_eq!(board.history.len(), steps + 1);
        assert!(board.undo());
        assert_eq!(board.pictures[0].centre(), (0.0, 0.0));
        assert!(board.redo());
        assert_eq!(board.pictures[0].centre(), (50.0, 30.0));
    }

    #[test]
    fn a_band_selects_what_it_touches() {
        let mut board = board();
        board.add(vec![incoming("a", 100, 100)], (0.0, 0.0));
        board.add(vec![incoming("b", 100, 100)], (300.0, 0.0));
        board.add(vec![incoming("c", 100, 100)], (0.0, 300.0));
        board.press(screen(&board, (-200.0, -200.0)), Held::default(), false);
        assert!(board.selected.is_empty(), "a press on the board clears it");
        board.drag(screen(&board, (260.0, 10.0)), false);
        let ids: HashSet<u64> = [0, 1].map(|i| board.pictures[i].id).into();
        assert_eq!(board.selected, ids);
        assert!(board.band().is_some());
        board.release();
        assert!(board.band().is_none());
        // Shift adds a second band's.
        board.press(screen(&board, (-10.0, 400.0)), Held { shift: true, command: false }, false);
        board.drag(screen(&board, (10.0, 260.0)), false);
        board.release();
        assert_eq!(board.selected.len(), 3);
        // A turned picture is touched only where it is, not its box.
        let mut turned = board.pictures[0].clone();
        turned.transform.rotation = 45.0;
        assert!(!overlaps(&turned.corners(), [60.0, 60.0, 80.0, 80.0]), "inside the box, outside the picture");
        assert!(overlaps(&turned.corners(), [60.0, -5.0, 80.0, 5.0]));
    }

    #[test]
    fn a_corner_scales_keeping_the_aspect_unless_shift() {
        let mut board = board();
        board.add(vec![incoming("a", 200, 100)], (0.0, 0.0));
        // The bottom right corner, dragged out along the diagonal.
        let (corner, _) = board.frame().expect("frame");
        assert_eq!(corner[2], (100.0, 50.0));
        board.press(screen(&board, (100.0, 50.0)), Held::default(), false);
        board.drag(screen(&board, (300.0, 150.0)), false);
        board.release();
        let picture = &board.pictures[0];
        assert!((picture.transform.scale - 2.0).abs() < 1e-6 && picture.transform.scale_y.is_none());
        assert_eq!(picture.corners()[0], (-100.0, -50.0), "the opposite corner stays");
        assert_eq!(picture.size(), (200, 100), "the pixels are untouched");
        // Shift: free, to the pointer on each side.
        board.press(screen(&board, (300.0, 150.0)), Held::default(), false);
        board.drag(screen(&board, (100.0, 250.0)), true);
        board.release();
        let picture = &board.pictures[0];
        assert!((picture.transform.scale - 1.0).abs() < 1e-6);
        assert_eq!(picture.transform.scale_y, Some(3.0));
        assert_eq!(picture.corners()[0], (-100.0, -50.0));
        assert_eq!(board.history.len(), 3);
    }

    #[test]
    fn just_outside_a_corner_turns_and_shift_snaps() {
        let mut board = board();
        board.add(vec![incoming("a", 200, 100)], (0.0, 0.0));
        let outside = screen(&board, (120.0, 70.0));
        assert_eq!(board.cursor(outside, false), Cursor::Turn);
        assert_eq!(board.cursor(screen(&board, (100.0, 50.0)), false), Cursor::ResizeDown);
        assert_eq!(board.cursor(screen(&board, (0.0, 0.0)), false), Cursor::Move);
        assert_eq!(board.cursor(screen(&board, (0.0, 0.0)), true), Cursor::Grab);
        board.press(outside, Held::default(), false);
        // A quarter turn round the centre: (120, 70) to (−70, 120).
        board.drag(screen(&board, (-70.0, 120.0)), false);
        board.release();
        let rotation = board.pictures[0].transform.rotation;
        assert!((rotation - 90.0).abs() < 1e-3, "{rotation}");
        assert_eq!(board.pictures[0].centre(), (0.0, 0.0), "about its centre");
        // Shift lands on a multiple of 15°.
        let near = board.frame().expect("frame").0[0];
        let press = screen(&board, (near.0 + 12.0, near.1 - 12.0));
        board.press(press, Held::default(), false);
        // 17° on from 90°: 105°.
        let (sin, cos) = 0.3f64.sin_cos();
        let from = board.camera.to_board(press);
        board.drag(screen(&board, (from.0 * cos - from.1 * sin, from.0 * sin + from.1 * cos)), true);
        board.release();
        let rotation = board.pictures[0].transform.rotation;
        assert!((rotation - 105.0).abs() < 1e-3, "{rotation}");
    }

    #[test]
    fn several_turn_and_scale_about_their_frame() {
        let mut board = board();
        board.add(vec![incoming("a", 100, 100)], (-100.0, 0.0));
        board.add(vec![incoming("b", 100, 100)], (100.0, 0.0));
        board.select_all();
        let (frame, single) = board.frame().expect("frame");
        assert!(!single);
        assert_eq!(frame, [(-150.0, -50.0), (150.0, -50.0), (150.0, 50.0), (-150.0, 50.0)]);
        // The bottom right corner to twice as far from the top left.
        board.press(screen(&board, (150.0, 50.0)), Held::default(), false);
        board.drag(screen(&board, (450.0, 150.0)), true);
        board.release();
        assert_eq!(board.pictures[0].centre(), (-50.0, 50.0));
        assert_eq!(board.pictures[1].centre(), (350.0, 50.0));
        assert!(board.pictures.iter().all(|p| (p.transform.scale - 2.0).abs() < 1e-6), "aspect kept for several");
    }

    #[test]
    fn flips_mirror_on_screen_and_arrange_reorders() {
        let mut board = board();
        board.add(vec![incoming("a", 10, 10), incoming("b", 10, 10), incoming("c", 10, 10)], (0.0, 0.0));
        let ids: Vec<u64> = board.pictures.iter().map(|p| p.id).collect();
        board.selected = HashSet::from([ids[0]]);
        board.pictures[0].transform.rotation = 30.0;
        assert!(board.flip(true));
        let flipped = board.pictures[0].transform;
        assert!(flipped.flip_x && !flipped.flip_y && flipped.rotation == -30.0);
        assert!(board.flip(false));
        assert!(board.pictures[0].transform.flip_y && board.pictures[0].transform.rotation == 30.0);

        let order = |board: &Board| board.pictures.iter().map(|p| p.id).collect::<Vec<_>>();
        assert!(board.arrange(Arrange::Up));
        assert_eq!(order(&board), [ids[1], ids[0], ids[2]]);
        assert!(board.arrange(Arrange::Top));
        assert_eq!(order(&board), [ids[1], ids[2], ids[0]]);
        assert!(!board.arrange(Arrange::Top), "already on top: no step");
        assert!(board.arrange(Arrange::Bottom));
        assert_eq!(order(&board), [ids[0], ids[1], ids[2]]);
        assert!(board.arrange(Arrange::Up) && board.arrange(Arrange::Down));
        assert_eq!(order(&board), [ids[0], ids[1], ids[2]]);
        assert!(board.delete());
        assert_eq!(order(&board), [ids[1], ids[2]]);
        assert!(board.undo());
        assert_eq!(board.pictures.len(), 3);
    }

    #[test]
    fn esc_puts_a_drag_back() {
        let mut board = board();
        board.add(vec![incoming("a", 100, 100)], (0.0, 0.0));
        let steps = board.history.len();
        board.press(screen(&board, (0.0, 0.0)), Held::default(), false);
        board.drag(screen(&board, (80.0, 80.0)), false);
        assert!(board.cancel());
        assert!(!board.release());
        assert_eq!(board.pictures[0].centre(), (0.0, 0.0));
        assert_eq!(board.history.len(), steps);
    }

    #[test]
    fn levels_halve_toward_the_size_on_screen() {
        let mut board = board();
        board.add(vec![incoming("a", 1000, 600)], (0.0, 0.0));
        let source = Rc::clone(&board.pictures[0].source);
        assert_eq!(source.image(1000.0).size().width, 1000);
        assert_eq!(source.image(400.0).size().width, 500);
        assert_eq!(source.image(100.0).size().width, 125);
        assert_eq!(source.image(0.01).size().width, 2, "never past one pixel");
        let half = source.image(500.0).to_rgba8().expect("pixels");
        assert_eq!(half.as_slice()[0], Rgba8Pixel { r: 90, g: 140, b: 200, a: 255 });
    }

    #[test]
    fn a_change_of_look_is_one_step_and_saved_only_when_set() {
        let mut board = board();
        board.add(vec![incoming("a", 10, 10)], (0.0, 0.0));
        let mark = board.with_document(|doc| doc.board.clone());
        assert_eq!(mark, Some(BoardLook::default()), "today's look writes only the mark");
        let steps = board.history.len();
        let dots = Look { grid: Some(Grid::Dots), ..Look::default() };
        assert!(board.set_look(dots));
        assert!(!board.set_look(dots), "the same look isn't a step");
        let light = Look { background: Some([0xf4, 0xf4, 0xef]), ..dots };
        assert!(board.set_look(light));
        assert_eq!(board.history.len(), steps + 2);
        let written = board.with_document(|doc| doc.board.clone()).expect("written");
        assert_eq!((written.background.as_deref(), written.grid.as_deref()), (Some("#f4f4ef"), Some("dots")));
        assert!(board.undo());
        assert_eq!(board.look(), dots);
        assert!(board.undo());
        assert_eq!(board.look(), Look::default());
        assert_eq!(board.pictures.len(), 1, "the pictures stay as they were");
        assert!(board.redo() && board.redo());
        assert_eq!(board.look(), light);
        board.clear();
        assert_eq!(board.look(), Look::default(), "a new board has today's look");
    }

    #[test]
    fn the_document_is_the_pictures_bounds_lent_and_given_back() {
        let mut board = board();
        board.add(vec![incoming("a", 100, 50)], (-200.0, -100.0));
        board.add(vec![incoming("b", 20, 20)], (300.0, 40.0));
        board.pictures[1].transform.rotation = 45.0;
        let bounds = board.bounds().expect("bounds");
        assert_eq!(bounds[0..2], [-250, -125]);
        let (width, layers) = board.with_document(|doc| {
            assert_eq!(doc.layers[0].props.x, 0);
            assert_eq!(doc.layers[1].props.transform.rotation, 45.0);
            assert_eq!(doc.layers[0].props.derived_from.as_deref(), Some("/pictures/a.png"));
            (doc.width, doc.layers.len())
        });
        assert_eq!((i64::from(width), layers), (bounds[2] - bounds[0], 2));
        assert_eq!(board.pictures[0].size(), (100, 50));
        assert_eq!(board.pictures[0].source.layer.borrow().pixels().dimensions(), (100, 50), "given back");
    }
}
