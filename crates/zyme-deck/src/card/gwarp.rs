//! Gwarp (Zyme Draw's `gwarp.jsx` on `warpMesh.js`, #780): the grid warp.
//! A lattice lies over the piece and the whole sheet bends to follow it;
//! nothing is cut, added or coloured, every pixel only moved. Drag a node,
//! or grab the surface between nodes and its cell's four corners move
//! together; the corners move too, so the piece can be thrown into
//! perspective, and the skirt keeps an edge pulled in covered.
//!
//! Zyme Draw's session, worked the same way: a press within 14 screen
//! pixels of a node takes it (the nearest, the last of a tie), else the
//! cell under the press, found on the surface 4 samples a cell; every node
//! held keeps its offset from the press, so nothing jumps. A press that
//! never moved is no step. Undo is per gesture and the lattice is the whole
//! state, so a step is a snapshot of the nodes (`Card::history`, `step`),
//! Grid and Reset included; a change of grid resamples the surface
//! (`Lattice::resample`), and on a flat sheet is no step, nor is a Reset
//! there. G hides the lattice (the handles stay live), Esc backs out a drag
//! under way and otherwise passes along.
//!
//! The bent piece is a layer the piece's size over it, Zyme Draw's
//! full-canvas overlay, drawn by `mesh::render` from the piece as dealt.
//! While a drag is under way it's drawn at a third (Zyme Draw's 800 × 1000
//! artboard, its `VIEW_DRAG`) and shown at the view's pixels over the
//! piece, as the canvas's own warp is ([452], `Piece::hold_view`): the
//! layer and the flatten wait for the release. The moment the hand is off
//! the sheet it's drawn at the master's own size into the layer, which is
//! what the commit's flatten bakes. Where the view can't be held so, the
//! proxy is laid into the layer in 3 × 3 blocks, as before, and the commit
//! draws again only if the last drawing was the proxy. The lattice is
//! shown as the canvas shows its own warp's (`Card::lattice`): its lines
//! along the surface, the nodes as squares.

use image::{Rgba, RgbaImage};
use zyme_canvas::rect::Rect;
use zyme_format::Layer;

use super::reveal::MASTER_SCALE;
use super::{Canvas, Card, Control, Ctx, Guides, Hotkey, Input, Picture, Reply, Touch, reopen, take_doc};
use crate::deck::Session;
use crate::mesh::{Lattice, Point, Texture, render};

/// The Grid slider's range, and where it opens (the registry's
/// `defaultControls`).
pub const GRID: (usize, usize) = (2, 5);
const GRID_OPEN: usize = 3;
/// How near a node a press takes it, in screen pixels.
const GRAB: f32 = 14.0;
/// Samples per cell when a lattice line is drawn as a curve.
const CURVE_SUB: usize = 6;
/// Samples per cell when the cell under a press is sought.
const FIND_SUB: usize = 4;

/// What Grid reads, "3×3": `round(value)` and this unit.
const UNITS: [&str; 6] = ["", "", "×2", "×3", "×4", "×5"];

/// The hover names, Zyme Draw's `title`s.
pub const GRID_TIP: &str = "How many divisions the lattice has — more points, finer control";
pub const RESET_TIP: &str = "Flatten the lattice back out";

/// What a press took hold of: a node, or a cell's four corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Node(usize, usize),
    Cell(usize, usize),
}

/// A drag under way: the lattice before it, whether it has moved, and
/// each node it holds with its offset from the press.
struct Held {
    before: Lattice,
    moved: bool,
    origin: Vec<(usize, Point)>,
}

/// What the warp is drawn from, at each of its two sizes.
struct Textures {
    fine: Texture,
    fast: Texture,
}

pub struct Gwarp {
    hint: &'static str,
    layer: usize,
    lattice: Lattice,
    past: Vec<Lattice>,
    future: Vec<Lattice>,
    held: Option<Held>,
    /// G: the lattice shown.
    shown: bool,
    textures: Option<Textures>,
    /// The layer holds the master-size drawing, not the proxy's.
    fine: bool,
    /// The proxy, drawn into while a drag is under way.
    proxy: RgbaImage,
    /// The drag under way is shown at the view's pixels (`hold_view`).
    viewing: bool,
}

impl Gwarp {
    pub fn new(hint: &'static str) -> Gwarp {
        Gwarp {
            hint,
            layer: 0,
            lattice: Lattice::new(GRID_OPEN),
            past: Vec::new(),
            future: Vec::new(),
            held: None,
            shown: true,
            textures: None,
            fine: true,
            proxy: RgbaImage::new(0, 0),
            viewing: false,
        }
    }

    /// The lattice as it stands.
    pub fn lattice_now(&self) -> &Lattice {
        &self.lattice
    }

    /// The node under `p` (canvas pixels), if any (`nodeAt`): within
    /// `GRAB` screen pixels, at this zoom.
    fn node_at(&self, canvas: &Canvas, p: (f32, f32)) -> Option<(usize, usize)> {
        let (w, h) = size(canvas);
        let reach = f64::from(GRAB / canvas.camera.zoom().max(f32::MIN_POSITIVE));
        let n = self.lattice.cells;
        let mut best = None;
        let mut best_d = reach * reach;
        for j in 0..=n {
            for i in 0..=n {
                let node = self.lattice.node(i, j);
                let (dx, dy) = (node.x * w - f64::from(p.0), node.y * h - f64::from(p.1));
                let d = dx * dx + dy * dy;
                if d <= best_d {
                    (best_d, best) = (d, Some((i, j)));
                }
            }
        }
        best
    }

    /// The cell under `p` (`cellAt`): the nearest sample of the surface,
    /// `FIND_SUB` a cell; out in the skirt, the nearest edge cell.
    fn cell_at(&self, canvas: &Canvas, p: (f32, f32)) -> (usize, usize) {
        let (w, h) = size(canvas);
        let n = self.lattice.cells;
        let surface = self.lattice.surface();
        let steps = n * FIND_SUB;
        let (mut bu, mut bv, mut bd) = (0.0, 0.0, f64::INFINITY);
        for j in 0..=steps {
            for i in 0..=steps {
                let (u, v) = (i as f64 / steps as f64, j as f64 / steps as f64);
                let q = surface.at(u, v);
                let (dx, dy) = (q.x * w - f64::from(p.0), q.y * h - f64::from(p.1));
                let d = dx * dx + dy * dy;
                if d < bd {
                    (bd, bu, bv) = (d, u, v);
                }
            }
        }
        let cell = |t: f64| ((t * n as f64).floor() as usize).min(n - 1);
        (cell(bu), cell(bv))
    }

    /// The nodes a grip holds, by index.
    fn held_nodes(&self, grip: Grip) -> Vec<usize> {
        let n = self.lattice.cells + 1;
        match grip {
            Grip::Node(i, j) => vec![j * n + i],
            Grip::Cell(i, j) => vec![j * n + i, j * n + i + 1, (j + 1) * n + i, (j + 1) * n + i + 1],
        }
    }

    /// The warp drawn into the layer at the master's size; while a drag is
    /// under way, the proxy standing in it at the view's pixels, or laid in
    /// blocks where the view isn't held.
    fn draw(&mut self, canvas: &mut Canvas) {
        let Some(textures) = &self.textures else { return };
        let (width, height) = canvas.piece.size();
        if self.held.is_some() && self.viewing {
            // The proxy stands in the layer at the view's pixels; the
            // layer is drawn at the release.
            render(&mut self.proxy, &textures.fast, &self.lattice);
            self.fine = false;
            canvas.piece.stand_view(self.proxy.clone(), Rect::sized(0, 0, width, height));
            return;
        }
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return };
        let pixels = layer.pixels_mut();
        if self.held.is_some() {
            render(&mut self.proxy, &textures.fast, &self.lattice);
            blow_up(&self.proxy, pixels);
            self.fine = false;
        } else {
            render(pixels, &textures.fine, &self.lattice);
            self.fine = true;
        }
        canvas.piece.touch(Rect::sized(0, 0, width, height));
    }

    /// The view held for a drag let go: the layer is drawn next.
    fn let_go(&mut self, canvas: &mut Canvas) {
        if std::mem::take(&mut self.viewing) {
            canvas.piece.let_go_view();
        }
    }

    /// A gesture done: `before` is the step back to it.
    fn record(&mut self, before: Lattice) {
        self.past.push(before);
        self.future.clear();
    }

    /// Esc: the drag under way backed out (`cancelDrag`).
    fn cancel(&mut self, canvas: &mut Canvas) -> bool {
        let Some(held) = self.held.take() else { return false };
        self.lattice = held.before;
        self.let_go(canvas);
        self.draw(canvas);
        true
    }

    /// A new grid: the surface resampled onto it, a step unless the sheet
    /// is flat.
    fn regrid(&mut self, canvas: &mut Canvas, cells: usize) -> bool {
        if cells == self.lattice.cells {
            return false;
        }
        let before = self.lattice.clone();
        self.lattice = before.resample(cells);
        self.held = None;
        if !self.lattice.is_flat() {
            self.record(before);
        }
        self.draw(canvas);
        true
    }

    /// Reset: the lattice flat again at its grid, a step; nothing on a
    /// flat sheet or mid-drag.
    fn reset(&mut self, canvas: &mut Canvas) -> bool {
        if self.held.is_some() || self.lattice.is_flat() {
            return false;
        }
        let flat = Lattice::new(self.lattice.cells);
        let before = std::mem::replace(&mut self.lattice, flat);
        self.record(before);
        self.draw(canvas);
        true
    }
}

/// The piece's size, as the lattice's normalized units are scaled.
fn size(canvas: &Canvas) -> (f64, f64) {
    let (w, h) = canvas.piece.size();
    (f64::from(w), f64::from(h))
}

/// `small` laid over the whole of `big`, each of its pixels a block.
fn blow_up(small: &RgbaImage, big: &mut RgbaImage) {
    let (sw, sh) = small.dimensions();
    let (bw, bh) = big.dimensions();
    if sw == 0 || sh == 0 {
        return;
    }
    let stride = bw as usize * 4;
    let columns: Vec<usize> = (0..u64::from(bw)).map(|x| (x * u64::from(sw) / u64::from(bw)) as usize * 4).collect();
    let from: &[u8] = small.as_raw();
    let to: &mut [u8] = big;
    let mut last = None;
    for y in 0..bh as usize {
        let sy = (y as u64 * u64::from(sh) / u64::from(bh)) as usize;
        let (done, rest) = to.split_at_mut(y * stride);
        let row = &mut rest[..stride];
        match last {
            // The row above read the same row: copy it.
            Some(above) if above == sy => row.copy_from_slice(&done[(y - 1) * stride..]),
            _ => {
                let line = &from[sy * sw as usize * 4..];
                for (pixel, &sx) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                    pixel.copy_from_slice(&line[sx..sx + 4]);
                }
            }
        }
        last = Some(sy);
    }
}

impl Default for Gwarp {
    fn default() -> Gwarp {
        Gwarp::new("")
    }
}

impl Card for Gwarp {
    /// The piece as dealt kept to draw from, at the master's size and a
    /// third, and the bent piece laid over it, flat: the piece itself.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let canvas = ctx.canvas;
        let mut doc = take_doc(canvas);
        let source = zyme_format::flatten(&doc);
        let third = 1.0 / f64::from(MASTER_SCALE);
        let fast = Texture::new(source.clone(), third);
        self.proxy = RgbaImage::from_pixel(fast.image.width(), fast.image.height(), Rgba([0, 0, 0, 0]));
        // At rest the warp is the piece, pixel for pixel
        // (`at_rest_the_warp_is_the_picture`).
        self.layer = doc.layers.len();
        doc.layers.push(Layer::new("Gwarp", source.clone()));
        self.textures = Some(Textures { fine: Texture::new(source, 1.0), fast });
        (self.lattice, self.past, self.future) = (Lattice::new(GRID_OPEN), Vec::new(), Vec::new());
        (self.held, self.shown, self.fine) = (None, true, true);
        reopen(canvas, doc);
        canvas.piece.choose(self.layer);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        let changed = match input {
            Input::Slide { key: "grid", value } => {
                let cells = (value.round().max(0.0) as usize).clamp(GRID.0, GRID.1);
                self.regrid(canvas, cells)
            }
            Input::Choose { key: "reset", .. } => self.reset(canvas),
            Input::Hotkey("lattice") => {
                self.shown = !self.shown;
                true
            }
            Input::Hotkey("cancel") => self.cancel(canvas),
            _ => false,
        };
        if changed { Reply::Changed } else { Reply::Nothing }
    }

    fn strokes(&self) -> bool {
        true
    }

    /// A press takes a node or a cell; its drag moves what it holds, drawn
    /// at the proxy; its release keeps the gesture and draws it at the
    /// master's size.
    fn stroke(&mut self, ctx: Ctx, touch: Touch) -> bool {
        let canvas = ctx.canvas;
        if self.textures.is_none() {
            return false;
        }
        let (w, h) = size(canvas);
        match touch {
            Touch::Down(x, y) => {
                let grip = match self.node_at(canvas, (x, y)) {
                    Some((i, j)) => Grip::Node(i, j),
                    None => {
                        let (i, j) = self.cell_at(canvas, (x, y));
                        Grip::Cell(i, j)
                    }
                };
                let at = Point { x: f64::from(x) / w, y: f64::from(y) / h };
                let origin = self
                    .held_nodes(grip)
                    .into_iter()
                    .map(|k| {
                        let node = self.lattice.nodes[k];
                        (k, Point { x: node.x - at.x, y: node.y - at.y })
                    })
                    .collect();
                self.held = Some(Held { before: self.lattice.clone(), moved: false, origin });
                self.viewing = canvas.piece.hold_view();
                false
            }
            Touch::To(x, y) => {
                let Some(held) = &mut self.held else { return false };
                let at = Point { x: f64::from(x) / w, y: f64::from(y) / h };
                for &(k, offset) in &held.origin {
                    self.lattice.nodes[k] = Point { x: at.x + offset.x, y: at.y + offset.y };
                }
                held.moved = true;
                self.draw(canvas);
                true
            }
            Touch::Up => {
                let Some(held) = self.held.take() else { return false };
                self.let_go(canvas);
                if held.moved {
                    self.record(held.before);
                }
                // Once more with the hand off the sheet, at the master's
                // size: a sharpen, not a change of shape.
                if !self.fine {
                    self.draw(canvas);
                }
                held.moved
            }
        }
    }

    /// The lattice's lines along the surface and its nodes, in canvas
    /// pixels; none while G hides them.
    fn lattice(&self, canvas: &Canvas) -> Option<Guides> {
        self.textures.as_ref()?;
        if !self.shown {
            return Some(Guides::default());
        }
        let (w, h) = size(canvas);
        let n = self.lattice.cells;
        let surface = self.lattice.surface();
        let steps = n * CURVE_SUB;
        let mut lines = String::new();
        let mut line = |at: &mut dyn FnMut(f64) -> Point| {
            for t in 0..=steps {
                let p = at(t as f64 / steps as f64);
                let verb = if t == 0 { 'M' } else { 'L' };
                lines.push_str(&format!("{verb} {:.1} {:.1} ", p.x * w, p.y * h));
            }
        };
        for i in 0..=n {
            let s = i as f64 / n as f64;
            line(&mut |t| surface.at(s, t));
            line(&mut |t| surface.at(t, s));
        }
        let nodes = self.lattice.nodes.iter().map(|p| ((p.x * w) as f32, (p.y * h) as f32)).collect();
        Some(Guides { nodes, lines })
    }

    /// The card's own Undo and Redo, a snapshot of the lattice a step.
    fn history(&self, _canvas: &Canvas) -> Option<(bool, bool)> {
        Some((!self.past.is_empty(), !self.future.is_empty()))
    }

    fn step(&mut self, ctx: Ctx, redo: bool) -> bool {
        if self.held.is_some() {
            return false;
        }
        let (from, to) = if redo { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
        let Some(back) = from.pop() else { return false };
        to.push(std::mem::replace(&mut self.lattice, back));
        self.draw(ctx.canvas);
        true
    }

    /// G hides the lattice (off Zyme Draw's sheet); Esc backs out a drag
    /// under way, and otherwise passes along.
    fn hotkeys(&self) -> Vec<Hotkey> {
        let mut keys = vec![Hotkey { key: 'g', shift: None, name: "lattice", sheet: false }];
        if self.held.is_some() {
            keys.push(Hotkey {
                key: char::from(slint::platform::Key::Escape),
                shift: None,
                name: "cancel",
                sheet: false,
            });
        }
        keys
    }

    /// The warp at the master's size stays for the deck's flatten; the
    /// lattice comes off.
    fn commit(&mut self, ctx: Ctx) {
        self.held = None;
        if !self.fine {
            self.draw(ctx.canvas);
        }
        self.textures = None;
    }

    fn cleanup(&mut self, _ctx: Ctx) {
        self.held = None;
        self.textures = None;
    }

    /// `GwarpTools`: the description, Grid ("3×3"), then Reset beside Undo
    /// and Redo.
    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let cells = self.lattice.cells;
        vec![
            Control::Hint(self.hint.to_owned()),
            Control::Slider {
                key: "grid",
                label: "Grid",
                value: cells as f32,
                min: GRID.0 as f32,
                max: GRID.1 as f32,
                unit: UNITS[cells.min(GRID.1)],
            },
            Control::Button { key: "reset", label: "Reset".to_owned() },
        ]
    }

    fn undoes(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proxy_is_laid_in_blocks() {
        let small = RgbaImage::from_fn(2, 2, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let mut big = RgbaImage::new(6, 6);
        blow_up(&small, &mut big);
        assert_eq!(big.get_pixel(2, 2).0, [0, 0, 0, 255]);
        assert_eq!(big.get_pixel(3, 2).0, [1, 0, 0, 255]);
        assert_eq!(big.get_pixel(5, 5).0, [1, 1, 0, 255]);
    }
}
