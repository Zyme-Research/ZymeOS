//! Promise: a collage tool with no undo (`apps/promise.md`). Pictures drop in
//! blind from `~/Zyme/Default` as layers; blur, noise, erase, smudge and warp work
//! them, each with a number of strokes per composition that runs down as
//! its button fades. Nothing can be taken back. Moving a layer and changing
//! its blend mode are free.
//!
//! Pixels are worked on the CPU, a gesture at a time, and only what changed
//! is flattened again; Slint draws the result through wgpu.

mod brush;
mod piece;
mod rect;
mod reveal;
mod smudge;
mod tools;
mod warp;

use std::cell::RefCell;
use std::rc::Rc;

use futures_channel::oneshot;
use image::RgbaImage;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use zyme_format::Blend;
use zyme_io::Draw;

use piece::Piece;
use reveal::{Effect, Reveal};
use smudge::Smudge;
use tools::{Budgets, Settings, Tool};
use warp::Lattice;

slint::include_modules!();

/// The blend modes, in the order of the panel's buttons.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// How near a press must be to a warp node to take it, in canvas pixels.
const NODE_REACH: f32 = 48.0;

/// A gesture in progress.
enum Stroke {
    Reveal(Reveal),
    Smudge(Smudge),
    Move {
        from: (f32, f32),
        start: (i32, i32),
    },
    Warp {
        node: usize,
        lattice: Lattice,
        /// The layer as it was and where it sat, which every step of the drag
        /// is warped from, so the drag bends it once, not over and over.
        before: RgbaImage,
        at: (i32, i32),
        bent: bool,
    },
}

struct Studio {
    piece: Piece,
    tool: Tool,
    settings: [Settings; Tool::ALL.len()],
    budgets: Budgets,
    input: Result<Draw, String>,
    stroke: Option<Stroke>,
    importing: bool,
    /// The save dialog is open.
    asking_where: bool,
    /// New was pressed once on an unsaved piece.
    confirm_new: bool,
    status: String,
}

impl Studio {
    fn new(input: Result<Draw, String>) -> Studio {
        Studio {
            piece: Piece::new(),
            tool: Tool::Move,
            settings: Tool::ALL.map(Tool::defaults),
            budgets: Budgets::full(),
            input,
            stroke: None,
            importing: false,
            asking_where: false,
            confirm_new: false,
            status: String::new(),
        }
    }

    fn settings(&self) -> Settings {
        self.settings[self.tool as usize]
    }

    fn press(&mut self, x: f32, y: f32) {
        self.confirm_new = false;
        let Some(layer) = self.piece.layer() else {
            self.status = "Import a picture first.".to_owned();
            return;
        };
        if !self.budgets.can_use(self.tool) {
            self.status = format!("{} is spent.", self.tool.name());
            return;
        }
        let at = (layer.props.x, layer.props.y);
        let (lx, ly) = (x - at.0 as f32, y - at.1 as f32);
        let settings = self.settings();
        self.stroke = match self.tool {
            Tool::Move => Some(Stroke::Move { from: (x, y), start: at }),
            Tool::Blur => Some(Stroke::Reveal(Reveal::begin(layer.pixels(), Effect::Blur(settings.radius), settings))),
            Tool::Noise => {
                Some(Stroke::Reveal(Reveal::begin(layer.pixels(), Effect::Noise(fastrand::u64(..)), settings)))
            }
            Tool::Erase => Some(Stroke::Reveal(Reveal::begin(layer.pixels(), Effect::Erase, settings))),
            Tool::Smudge => Some(Stroke::Smudge(Smudge::begin(settings, fastrand::u64(..)))),
            Tool::Warp => {
                let lattice = Lattice::new(layer.pixels().width(), layer.pixels().height());
                lattice.nearest(lx, ly, NODE_REACH).map(|node| Stroke::Warp {
                    node,
                    lattice,
                    before: layer.pixels().clone(),
                    at,
                    bent: false,
                })
            }
        };
        if self.tool.is_brush() {
            self.drag(x, y);
        }
    }

    fn drag(&mut self, x: f32, y: f32) {
        let Some(stroke) = &mut self.stroke else { return };
        let Some(layer) = self.piece.layer_mut() else { return };
        let (lx, ly) = (x - layer.props.x as f32, y - layer.props.y as f32);
        match stroke {
            Stroke::Reveal(reveal) => {
                let changed = reveal.to(layer.pixels_mut(), lx, ly);
                self.piece.touch_layer(changed);
            }
            Stroke::Smudge(smudge) => {
                let changed = smudge.to(layer.pixels_mut(), lx, ly);
                self.piece.touch_layer(changed);
            }
            Stroke::Move { from, start } => {
                let to = (start.0 + (x - from.0).round() as i32, start.1 + (y - from.1).round() as i32);
                if to != (layer.props.x, layer.props.y) {
                    let old = self.piece.layer_rect();
                    if let Some(layer) = self.piece.layer_mut() {
                        (layer.props.x, layer.props.y) = to;
                    }
                    let new = self.piece.layer_rect();
                    self.piece.touch(old.union(new));
                    self.piece.unsaved = true;
                }
            }
            Stroke::Warp { node, lattice, before, at, bent } => {
                lattice.set(*node, x - at.0 as f32, y - at.1 as f32);
                let (pixels, dx, dy) = warp::warp(before, lattice);
                let old = self.piece.layer_rect();
                if let Some(layer) = self.piece.layer_mut() {
                    layer.set_pixels(pixels);
                    (layer.props.x, layer.props.y) = (at.0 + dx, at.1 + dy);
                }
                self.piece.touch(old.union(self.piece.layer_rect()));
                *bent = true;
            }
        }
    }

    /// Ends the gesture. A stroke that marked pixels spends one of its tool's.
    fn release(&mut self) {
        let Some(stroke) = self.stroke.take() else { return };
        let spent = match stroke {
            Stroke::Reveal(_) | Stroke::Smudge(_) => true,
            Stroke::Warp { bent, .. } => bent,
            Stroke::Move { .. } => false,
        };
        if spent {
            self.budgets.spend(self.tool);
            self.piece.unsaved = true;
            self.status = match self.budgets.left(self.tool) {
                Some(0) => format!("{} is spent.", self.tool.name()),
                _ => String::new(),
            };
        }
    }

    /// The nodes to show: the lattice being dragged, or an unbent one over
    /// the current layer while Warp is the tool and can still be used.
    fn nodes(&self) -> Vec<Node> {
        let (lattice, at) = match &self.stroke {
            Some(Stroke::Warp { lattice, at, .. }) => (lattice.clone(), *at),
            _ => match self.piece.layer() {
                Some(layer) if self.tool == Tool::Warp && self.budgets.can_use(Tool::Warp) => {
                    (Lattice::new(layer.pixels().width(), layer.pixels().height()), (layer.props.x, layer.props.y))
                }
                _ => return Vec::new(),
            },
        };
        lattice.nodes().iter().map(|&(x, y)| Node { x: x + at.0 as f32, y: y + at.1 as f32 }).collect()
    }

    fn new_piece(&mut self) {
        if self.piece.unsaved && !self.confirm_new {
            self.confirm_new = true;
            self.status = "This piece isn't saved. New again to start over.".to_owned();
            return;
        }
        self.piece = Piece::new();
        self.budgets = Budgets::full();
        self.stroke = None;
        self.confirm_new = false;
        self.status = String::new();
    }
}

/// Puts everything but the canvas on screen.
fn show(app: &App, studio: &Studio) {
    let tools: Vec<ToolButton> = Tool::ALL
        .iter()
        .map(|&tool| {
            let left = studio.budgets.left(tool);
            ToolButton {
                name: tool.name().into(),
                key: tool.key().into(),
                left: left.map_or_else(SharedString::new, |left| left.to_string().into()),
                wear: match (left, tool.budget()) {
                    (Some(left), Some(budget)) if budget > 0 => left as f32 / budget as f32,
                    _ => 1.0,
                },
                spent: left == Some(0),
                active: tool == studio.tool,
            }
        })
        .collect();
    app.set_tools(ModelRc::new(VecModel::from(tools)));
    app.set_tool_name(studio.tool.name().into());
    app.set_brush(studio.tool.is_brush());
    app.set_blur(studio.tool == Tool::Blur);
    let settings = studio.settings();
    app.set_size(settings.size);
    app.set_softness(settings.softness);
    app.set_strength(settings.strength);
    app.set_radius(settings.radius);

    app.set_imports_left(studio.budgets.imports().to_string().into());
    app.set_can_import(studio.budgets.imports() > 0 && !studio.importing);

    let layers = &studio.piece.doc.layers;
    let rows: Vec<LayerRow> = layers
        .iter()
        .enumerate()
        .rev()
        .map(|(index, layer)| LayerRow {
            name: layer.props.name.as_str().into(),
            blend: blend_name(layer.props.blend).into(),
            current: studio.piece.current == Some(index),
        })
        .collect();
    app.set_layers(ModelRc::new(VecModel::from(rows)));
    app.set_blend(
        studio.piece.layer().and_then(|layer| BLENDS.iter().position(|&b| b == layer.props.blend)).map_or(-1, |i| i as i32),
    );
    app.set_nodes(ModelRc::new(VecModel::from(studio.nodes())));
    app.set_status(studio.status.as_str().into());
}

fn redraw(app: &App, studio: &mut Studio) {
    if let Some(image) = studio.piece.redraw() {
        app.set_canvas(image);
    }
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

/// Draws a picture from the input folder blind, reads and scales it on a thread of
/// its own, and drops it in as the top layer. An import is spent only when
/// the picture lands.
fn import(app: &App, studio: &Rc<RefCell<Studio>>) {
    let drawn = {
        let mut s = studio.borrow_mut();
        if s.importing || s.budgets.imports() == 0 {
            return;
        }
        let drawn = match &mut s.input {
            Ok(input) => input.draw().map_err(|e| format!("can't read {}: {e}", input.root().display())),
            Err(e) => Err(e.clone()),
        };
        match drawn {
            Ok(Some(drawn)) => {
                s.importing = true;
                drawn
            }
            Ok(None) => {
                let place = s.input.as_ref().map(|input| input.root().display().to_string()).unwrap_or_default();
                s.status = format!("Nothing to import: put pictures in {place}.");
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
    std::thread::spawn(move || {
        let read = image::open(&path).map(|image| piece::fit(image.to_rgba8())).map_err(|e| e.to_string());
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
            Ok(pixels) if s.budgets.spend_import() => {
                s.piece.place(name, pixels, drawn.derived_from);
                s.status = String::new();
            }
            Ok(_) => {}
            Err(e) => s.status = format!("Couldn't read {name}: {e}"),
        }
        redraw(&app, &mut s);
        show(&app, &s);
    });
}

/// Save saves in place once the piece has somewhere to go, and asks where
/// the first time, offering `untitled.zyme`. Save As (`ask`) always asks,
/// offering where it is now; the piece then belongs to the new place.
fn save(app: &App, studio: &Rc<RefCell<Studio>>, ask: bool) {
    let suggested = {
        let mut s = studio.borrow_mut();
        if s.asking_where {
            return;
        }
        if s.piece.saved_to.is_some() && !ask {
            let result = s.piece.save(None);
            finish_save(app, &mut s, result);
            return;
        }
        s.asking_where = true;
        s.piece.suggested()
    };
    let title = if ask { "Save the piece as" } else { "Save the piece" };
    let (app, studio) = (app.as_weak(), Rc::clone(studio));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::save_file(title, &suggested).await;
        let Some(app) = app.upgrade() else { return };
        let mut s = studio.borrow_mut();
        s.asking_where = false;
        let Some(path) = chosen else { return };
        let result = s.piece.save(Some(&path));
        finish_save(&app, &mut s, result);
    });
}

fn finish_save(app: &App, studio: &mut Studio, result: Result<std::path::PathBuf, String>) {
    studio.status = match result {
        Ok(path) => format!("Saved {}", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())),
        Err(e) => format!("Couldn't save: {e}"),
    };
    show(app, studio);
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    app.set_canvas_width(piece::WIDTH as i32);
    app.set_canvas_height(piece::HEIGHT as i32);
    let studio = Rc::new(RefCell::new(Studio::new(Draw::open().map_err(|e| format!("no input folder: {e}")))));
    if let Err(e) = &studio.borrow().input {
        studio.borrow_mut().status = e.clone();
    }
    {
        let mut s = studio.borrow_mut();
        redraw(&app, &mut s);
        show(&app, &s);
    }

    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_tool_chosen(move |index| {
            let (Some(app), Some(tool)) = (weak.upgrade(), Tool::from_index(index)) else { return };
            let mut s = studio.borrow_mut();
            if s.stroke.is_some() || !s.budgets.can_use(tool) {
                return;
            }
            s.tool = tool;
            s.status = String::new();
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_settings_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            let tool = s.tool as usize;
            let settings = &mut s.settings[tool];
            settings.size = app.get_size();
            settings.softness = app.get_softness();
            settings.strength = app.get_strength();
            settings.radius = app.get_radius();
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_pressed(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.press(x, y);
            redraw(&app, &mut s);
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_moved(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.drag(x, y);
            redraw(&app, &mut s);
            if matches!(s.stroke, Some(Stroke::Warp { .. })) {
                app.set_nodes(ModelRc::new(VecModel::from(s.nodes())));
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.release();
            redraw(&app, &mut s);
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_chosen(move |row| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            if s.stroke.is_some() {
                return;
            }
            // Rows are top first; layers bottom first.
            let count = s.piece.doc.layers.len();
            if let Some(index) = usize::try_from(row).ok().filter(|&row| row < count).map(|row| count - 1 - row) {
                s.piece.current = Some(index);
            }
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_blend_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(&blend) = usize::try_from(index).ok().and_then(|i| BLENDS.get(i)) else { return };
            let mut s = studio.borrow_mut();
            let area = s.piece.layer_rect();
            if let Some(layer) = s.piece.layer_mut().filter(|layer| layer.props.blend != blend) {
                layer.props.blend = blend;
                s.piece.touch(area);
                s.piece.unsaved = true;
            }
            redraw(&app, &mut s);
            show(&app, &s);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_import(move || {
            if let Some(app) = weak.upgrade() {
                import(&app, &studio);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_save(move || {
            if let Some(app) = weak.upgrade() {
                save(&app, &studio, false);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_save_as(move || {
            if let Some(app) = weak.upgrade() {
                save(&app, &studio, true);
            }
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_new_piece(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.new_piece();
            redraw(&app, &mut s);
            show(&app, &s);
        });
    }

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn studio_with_a_layer() -> Studio {
        let mut studio = Studio::new(Err("no input folder in tests".to_owned()));
        studio.piece.place("test".to_owned(), RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])), "test.png".to_owned());
        studio
    }

    fn stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
        studio.press(from.0, from.1);
        studio.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        studio.drag(to.0, to.1);
        studio.release();
    }

    #[test]
    fn a_stroke_spends_one_and_a_spent_tool_does_nothing() {
        let mut studio = studio_with_a_layer();
        studio.tool = Tool::Erase;
        let budget = Tool::Erase.budget().unwrap_or_default();
        for _ in 0..budget {
            stroke(&mut studio, (800.0, 1000.0), (820.0, 1000.0));
        }
        assert_eq!(studio.budgets.left(Tool::Erase), Some(0));
        studio.press(800.0, 1000.0);
        assert!(studio.stroke.is_none());
    }

    #[test]
    fn moving_is_free() {
        let mut studio = studio_with_a_layer();
        let x = studio.piece.layer().map(|layer| layer.props.x);
        stroke(&mut studio, (800.0, 1000.0), (850.0, 1000.0));
        assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x + 50));
        assert_eq!(studio.budgets.left(Tool::Move), None);
    }

    #[test]
    fn a_warp_spends_only_if_it_bends() {
        let mut studio = studio_with_a_layer();
        studio.tool = Tool::Warp;
        let budget = Tool::Warp.budget();
        // Far from every node: nothing happens.
        stroke(&mut studio, (100.0, 100.0), (120.0, 100.0));
        assert_eq!(studio.budgets.left(Tool::Warp), budget);
        // The top-left node of the layer, dragged out.
        let (x, y) = studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
        stroke(&mut studio, (x, y), (x - 30.0, y - 30.0));
        assert_eq!(studio.budgets.left(Tool::Warp), budget.map(|b| b - 1));
        assert!(studio.piece.layer().is_some_and(|layer| layer.pixels().width() > 200));
    }
}
