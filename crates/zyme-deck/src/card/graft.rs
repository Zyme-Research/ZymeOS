//! The graft chassis (Zyme Draw's `graftCardFactory.jsx`, `stamp.jsx` and
//! the placement): pictures placed over the piece in a blend, moved,
//! scaled and turned with Move's handles, with the standing mask brush
//! (`maskControls.jsx`): Arrange, Erase and Restore. Ghost (screen), Stain
//! (multiply) and Stamp (a cutout) are one config each; the opening's
//! placement and the Stash Return's are this with no grid.
//!
//! Each picture is a layer of its own with a white mask, so erasing hides
//! and restoring brings back, and nothing is lost until the commit
//! flattens it. Opacity, brightness and contrast are the layer's own,
//! live, as Z's are.

use image::{GrayImage, Luma, imageops};
use zyme_canvas::{Greys, Kind};
use zyme_format::{Adjust, Blend, Layer, Mask};

use super::{Canvas, Card, Control, Ctx, Cutter, Input, Pick, Picture, Reply, reopen, share, take_doc};
use crate::deck::Session;

/// How far each picture after the first lands down and right of the last,
/// in canvas pixels, so every one stays grabbable (`core/app-feel.md`
/// §3.2).
const CASCADE: i32 = 36;

/// The standing mask brush's modes (Zyme Draw's W, E, R). Soften isn't
/// here: the canvas has no feathering brush for a mask yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Arrange,
    Erase,
    Restore,
}

const MODES: [(Mode, &str, char); 3] =
    [(Mode::Arrange, "Arrange", 'w'), (Mode::Erase, "Erase", 'e'), (Mode::Restore, "Restore", 'r')];

/// The modes' keys, under them: the panel names each key in words, as it
/// has no hover names yet.
const KEYS: &str = "W arrange · E erase · R restore. Double-click a picture to arrange it.";

/// What makes one graft card itself.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub pick: Option<Pick>,
    pub blend: Blend,
    /// The share of a landed picture's size it's placed at: a stamp starts
    /// at half, "a stamp on the piece, not a whole new image".
    pub scale: f32,
    /// The lowercase noun the brush's hints use ("the ghost").
    pub subject: &'static str,
    /// What the panel says while arranging.
    pub arrange: &'static str,
    /// Opacity, brightness and contrast in the panel (a card's; the
    /// placements have none).
    pub sliders: Sliders,
    pub cutter: Option<Cutter>,
    pub waiting: &'static str,
}

/// Which of the picture's own sliders a graft shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sliders {
    None,
    Opacity,
    All,
}

pub struct Graft {
    config: Config,
    mode: Mode,
    /// Percent.
    opacity: f32,
    brightness: f32,
    contrast: f32,
    /// How many layers the piece had before the pictures: what `cleanup`
    /// keeps.
    base: usize,
    /// What reading or cutting the picture said (Stamp's degraded mode).
    note: Option<String>,
}

impl Graft {
    pub fn new(config: Config) -> Graft {
        Graft { config, mode: Mode::Arrange, opacity: 100.0, brightness: 0.0, contrast: 0.0, base: 0, note: None }
    }

    /// A placement: the opening's, or the stashed picture's coming home.
    pub fn placement(arrange: &'static str) -> Graft {
        Graft::new(Config {
            pick: None,
            blend: Blend::Normal,
            scale: 1.0,
            subject: "an image",
            arrange,
            sliders: Sliders::None,
            cutter: None,
            waiting: "Loading images…",
        })
    }

    fn set_mode(&mut self, canvas: &mut Canvas, mode: Mode) {
        self.mode = mode;
        // Erase paints the mask black, Restore white.
        canvas.greys = Greys::with_fore(if mode == Mode::Restore { 255 } else { 0 });
    }

    fn hint(&self) -> String {
        if let Some(note) = &self.note {
            return note.clone();
        }
        match self.mode {
            Mode::Arrange => self.config.arrange.to_owned(),
            Mode::Erase => format!("Paint over {} to erase it.", self.config.subject),
            Mode::Restore => format!("Paint to bring erased areas of {} back.", self.config.subject),
        }
    }
}

impl Card for Graft {
    fn pick(&self) -> Option<Pick> {
        self.config.pick
    }

    fn cutter(&self) -> Option<Cutter> {
        self.config.cutter
    }

    fn waiting(&self) -> &'static str {
        self.config.waiting
    }

    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, note: Option<String>) {
        self.note = note;
        let mut doc = take_doc(ctx.canvas);
        self.base = doc.layers.len();
        let (centre_x, centre_y) = (doc.width as i32 / 2, doc.height as i32 / 2);
        for (n, picture) in pictures.into_iter().enumerate() {
            let pixels = if self.config.scale < 1.0 {
                let (width, height) = picture.pixels.dimensions();
                let at = |side: u32| ((side as f32 * self.config.scale).round() as u32).max(1);
                imageops::resize(&picture.pixels, at(width), at(height), imageops::FilterType::CatmullRom)
            } else {
                picture.pixels
            };
            let (width, height) = pixels.dimensions();
            let mut layer = Layer::new(picture.name, pixels);
            let step = CASCADE * n as i32;
            // Twice the centre less the size, halved, as the canvas centres
            // an import.
            layer.props.x = (2 * (centre_x + step) - width as i32) / 2;
            layer.props.y = (2 * (centre_y + step) - height as i32) / 2;
            layer.props.blend = self.config.blend;
            layer.props.derived_from = Some(picture.derived_from);
            layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([255])), 0));
            doc.layers.push(layer);
        }
        reopen(ctx.canvas, doc);
        self.set_mode(ctx.canvas, Mode::Arrange);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        match input {
            Input::Choose { key: "mode", option } => match MODES.get(option) {
                Some(&(mode, _, _)) => self.set_mode(canvas, mode),
                None => return Reply::Nothing,
            },
            Input::Key(letter) => match MODES.iter().find(|(_, _, key)| *key == letter) {
                Some(&(mode, _, _)) => self.set_mode(canvas, mode),
                None => return Reply::Nothing,
            },
            Input::Slide { key: "size", value } => canvas.settings_of_mut(Kind::Brush).size = value,
            Input::Slide { key: "strength", value } => canvas.settings_of_mut(Kind::Brush).strength = share(value),
            Input::Slide { key: "softness", value } => canvas.settings_of_mut(Kind::Brush).softness = share(value),
            Input::Slide { key: "opacity", value } => {
                self.opacity = value;
                canvas.piece.adjust_opacity(share(value));
            }
            Input::Slide { key: "brightness", value } => {
                self.brightness = value;
                canvas.piece.adjust_layer(Adjust {
                    brightness: self.brightness,
                    contrast: self.contrast,
                    ..Adjust::default()
                });
            }
            Input::Slide { key: "contrast", value } => {
                self.contrast = value;
                canvas.piece.adjust_layer(Adjust {
                    brightness: self.brightness,
                    contrast: self.contrast,
                    ..Adjust::default()
                });
            }
            // A slider let go: what it changed is one undo step.
            Input::Release { .. } => canvas.piece.settle_props(),
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.base);
        reopen(ctx.canvas, doc);
    }

    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let chosen = MODES.iter().position(|&(mode, _, _)| mode == self.mode).unwrap_or_default();
        let mut rows = vec![
            Control::Hint(self.hint()),
            Control::Modes {
                key: "mode",
                options: MODES.iter().map(|(_, name, _)| (*name).to_owned()).collect(),
                chosen,
            },
            Control::Hint(KEYS.to_owned()),
        ];
        if self.mode != Mode::Arrange {
            rows.extend(super::reveal::brush_sliders(canvas));
        }
        if self.config.sliders != Sliders::None {
            rows.push(Control::Slider {
                key: "opacity",
                label: "Opacity",
                value: self.opacity,
                min: 5.0,
                max: 100.0,
                unit: "%",
            });
        }
        if self.config.sliders == Sliders::All {
            rows.push(Control::Slider {
                key: "brightness",
                label: "Brightness",
                value: self.brightness,
                min: -100.0,
                max: 100.0,
                unit: "",
            });
            rows.push(Control::Slider {
                key: "contrast",
                label: "Contrast",
                value: self.contrast,
                min: -100.0,
                max: 100.0,
                unit: "",
            });
        }
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(if self.mode == Mode::Arrange { Kind::Move } else { Kind::Brush })
    }
}
