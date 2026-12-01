//! `zyme-deck --bench` ([452], `core/performance.md`): Deck's gestures
//! played on its own window at the master's 2400 × 3000, Z's benchmark's
//! shape (`zyme-z --bench`), and their times printed as a table.
//!
//! Each gesture gets a fresh session dealt from a deck of the one card it
//! needs, over a scratch folder of generated pictures (the opening's two
//! both placed), then is played through the window's own callbacks, the
//! ones the view and the panel call: a press, `MOVES` moves, a release; a
//! slider's drag is `MOVES` values slid and the slider let go. A 1 ms timer
//! sends one move a tick, so a tick's gap after a move is the move's whole
//! cost: the card's or the canvas's work, and, for the move a paced frame
//! falls on, the frame, the image set on the window and Qt painting it.
//! The work a deal asks for (a grid's tiles, Reverberate's cutout) runs at
//! once, with a stand-in cutter (the picture's middle), so no model is
//! loaded; no sound plays, no guide opens, and Deck's folders and settings
//! (`io.json`, `deck.json`) are a scratch folder's. With no display it runs on
//! Qt offscreen, and says so.

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use image::{GrayImage, Luma, Rgba, RgbaImage};
use slint::{ComponentHandle, LogicalSize, Timer, TimerMode};
use zyme_deck::card::{Control, Input};
use zyme_deck::deck::{Line, Session};
use zyme_deck::registry::Kit;
use zyme_deck::studio::{SIZE, SLUG, Studio};
use zyme_io::Config;

use crate::{App, CanvasState, show};

/// The command-line switch.
pub const FLAG: &str = "--bench";

/// Moves per gesture.
const MOVES: usize = 120;

/// Ticks the window is left to settle before the first gesture, and
/// after each gesture's deal before its press.
const SETTLE: usize = 200;
const PAUSE: usize = 30;

/// The window, in logical pixels: Z's benchmark's.
const WINDOW: (f32, f32) = (1600.0, 1000.0);

/// The environment switch that plays only the gestures whose names hold
/// its text (`ZYME_BENCH_ONLY=slider`).
const ONLY: &str = "ZYME_BENCH_ONLY";

/// A frame at 60 frames a second (`core/performance.md`, rule 1).
const BUDGET: Duration = Duration::from_micros(16_667);

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

/// The benchmark is running: the work a deal asks for is done at once, and
/// no sound plays.
pub fn running() -> bool {
    RUNNING.with(Cell::get)
}

/// Where the benchmark draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// A real window, through the backend and the compositor.
    Window,
    /// Qt offscreen, as asked (`QT_QPA_PLATFORM=offscreen`), or because
    /// there's no display.
    Offscreen { asked: bool },
}

impl Screen {
    /// Before the platform starts, as Z's: offscreen as asked, or, on Linux
    /// with neither Wayland nor X11, Qt offscreen in place of a display.
    pub fn choose() -> Screen {
        let screen = if std::env::var("QT_QPA_PLATFORM").is_ok_and(|platform| platform == "offscreen") {
            Screen::Offscreen { asked: true }
        } else if cfg!(target_os = "linux")
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
            && std::env::var_os("DISPLAY").is_none()
        {
            // SAFETY: first thing in `main`, before any other thread.
            unsafe { std::env::set_var("QT_QPA_PLATFORM", "offscreen") };
            Screen::Offscreen { asked: false }
        } else {
            return Screen::Window;
        };
        // Nothing is typed offscreen and no dialog shows (Z's reasons).
        for var in ["QT_QPA_PLATFORMTHEME", "QT_IM_MODULE"] {
            // SAFETY: as above.
            unsafe { std::env::remove_var(var) };
        }
        screen
    }

    fn says(self) -> &'static str {
        match self {
            Screen::Window => "On screen: a real Deck window, so the backend's paint and the compositor are measured.",
            Screen::Offscreen { asked: true } => {
                "Qt offscreen (QT_QPA_PLATFORM=offscreen): Deck and Qt's paint are measured; the compositor and the screen are not."
            }
            Screen::Offscreen { asked: false } => {
                "No display, so Qt offscreen: Deck and Qt's paint are measured; the compositor and the screen are not."
            }
        }
    }
}

/// What a gesture does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    /// The placement's standing mask brush, Erase, at its largest size,
    /// across the picture.
    Mask,
    /// A card's own brush at its largest size, across the piece: `id`.
    Brush(&'static str),
    /// Gwarp: the lattice's first inner node dragged towards the middle.
    Gwarp,
    /// The placement's Move: the picture dragged by its middle.
    Move,
    /// The placement's Move: the picture's bottom right handle dragged in.
    Handle,
    /// A card's slider (`key`) dragged from its least to its most and back.
    Slider(&'static str, &'static str),
}

impl Gesture {
    const ALL: [Gesture; 11] = [
        Gesture::Mask,
        Gesture::Brush("bruise"),
        Gesture::Brush("smieer"),
        Gesture::Brush("reverberate"),
        Gesture::Gwarp,
        Gesture::Move,
        Gesture::Handle,
        Gesture::Slider("bruise", "hue"),
        Gesture::Slider("hue", "hue"),
        Gesture::Slider("blur", "radius"),
        Gesture::Slider("dust", "size"),
    ];

    fn name(self) -> String {
        match self {
            Gesture::Mask => "Mask brush, largest".to_owned(),
            Gesture::Brush(id) => format!("{} brush, largest", title(id)),
            Gesture::Gwarp => "Gwarp node".to_owned(),
            Gesture::Move => "Move".to_owned(),
            Gesture::Handle => "Move's handle".to_owned(),
            Gesture::Slider(id, key) => format!("{} slider ({key})", title(id)),
        }
    }

    /// The card dealt for it: none for the placement's.
    fn card(self) -> Option<&'static str> {
        match self {
            Gesture::Mask | Gesture::Move | Gesture::Handle => None,
            Gesture::Brush(id) | Gesture::Slider(id, _) => Some(id),
            Gesture::Gwarp => Some("gwarp"),
        }
    }
}

fn title(id: &str) -> String {
    let mut chars = id.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// One gesture's numbers.
struct Measured {
    name: String,
    press: Duration,
    release: Duration,
    gaps: Vec<Duration>,
    /// What went wrong setting it up, if it couldn't be played.
    wrong: Option<String>,
    /// The timing rows of its drawn frames (`zyme_canvas::perf`).
    frames: Vec<zyme_canvas::perf::Tally>,
}

/// What a gesture plays, once set up.
enum Play {
    /// Screen points from the press.
    Path(Vec<(f32, f32)>),
    /// A slider's row and its values.
    Slide(i32, Vec<f32>),
}

/// The benchmark under way: a gesture at a time, a tick at a time.
struct Run {
    pass: usize,
    tick: usize,
    settled: usize,
    play: Option<Play>,
    last: Instant,
    measured: Option<Measured>,
    done: Rc<RefCell<Vec<Measured>>>,
    folder: PathBuf,
}

/// The results, read after the event loop ends; the scratch folder goes
/// with it.
pub struct Bench {
    screen: Screen,
    done: Rc<RefCell<Vec<Measured>>>,
    started: Instant,
    folder: PathBuf,
    _timer: Timer,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Stamp's cutter, standing in for the model: the picture's middle.
fn stand_in(pixels: &RgbaImage) -> Result<GrayImage, String> {
    let (width, height) = pixels.dimensions();
    Ok(GrayImage::from_fn(width, height, |x, y| {
        let inside = (width / 4..width * 3 / 4).contains(&x) && (height / 4..height * 3 / 4).contains(&y);
        Luma([if inside { 255 } else { 0 }])
    }))
}

/// Deeper's Upscaler: never opened here.
fn no_upscaler(_: zyme_upscaler::Options) -> Result<zyme_upscaler::Upscaler, zyme_upscaler::Error> {
    Err(zyme_upscaler::Error::Missing(PathBuf::from("realesr-general-x4v3.onnx")))
}

/// Twelve pictures of seeded noise over stripes, 960 × 1200, so a blur, a
/// smudge or a warp has something to move everywhere.
fn pictures(folder: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let mut rng = fastrand::Rng::with_seed(452);
    for n in 0..12 {
        let base = [rng.u8(..), rng.u8(..), rng.u8(..)];
        let picture = RgbaImage::from_fn(960, 1200, |x, y| {
            let stripe = if (x / 24 + y / 40) % 2 == 0 { 1 } else { 3 };
            let grain = rng.u8(..48);
            let [r, g, b] = base.map(|c| (c / stripe).saturating_add(grain));
            Rgba([r, g, b, 255])
        });
        picture.save(folder.join(format!("bench-{n:02}.png"))).map_err(std::io::Error::other)?;
    }
    Ok(())
}

/// Starts the benchmark on Deck's window: every gesture, then the event
/// loop ends.
pub fn start(app: &App, studio: &Rc<RefCell<Studio>>, screen: Screen) -> std::io::Result<Bench> {
    println!("Deck benchmark: please don't touch the Deck window while it runs (about a minute).");
    RUNNING.with(|running| running.set(true));
    zyme_canvas::perf::switch_on();
    zyme_canvas::perf::keep(true);
    let folder = std::env::temp_dir().join(format!("zyme-deck-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    pictures(&folder.join("in"))?;
    app.window().set_size(LogicalSize::new(WINDOW.0, WINDOW.1));
    let done = Rc::new(RefCell::new(Vec::new()));
    let mut run = Run {
        pass: 0,
        tick: 0,
        settled: 0,
        play: None,
        last: Instant::now(),
        measured: None,
        done: Rc::clone(&done),
        folder: folder.clone(),
    };
    let (weak, studio) = (app.as_weak(), Rc::clone(studio));
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(1), move || {
        if let Some(app) = weak.upgrade() {
            run.tick(&app, &studio);
        }
    });
    Ok(Bench { screen, done, started: Instant::now(), folder, _timer: timer })
}

impl Run {
    fn tick(&mut self, app: &App, studio: &Rc<RefCell<Studio>>) {
        let gap = self.last.elapsed();
        self.last = Instant::now();
        if self.settled < SETTLE {
            self.settled += 1;
            return;
        }
        let Some(&gesture) = Gesture::ALL.get(self.pass) else {
            let _ = slint::quit_event_loop();
            return;
        };
        let state = app.global::<CanvasState>();
        match self.tick.checked_sub(PAUSE + 1) {
            // `ZYME_BENCH_ONLY`: the gestures whose names hold it.
            None if self.tick == 0
                && std::env::var(ONLY)
                    .is_ok_and(|only| !gesture.name().to_lowercase().contains(&only.to_lowercase())) =>
            {
                self.pass += 1;
                return;
            }
            None if self.tick == 0 => {
                let mut measured = Measured {
                    name: gesture.name(),
                    press: Duration::ZERO,
                    release: Duration::ZERO,
                    gaps: Vec::new(),
                    wrong: None,
                    frames: Vec::new(),
                };
                match self.set_up(app, studio, gesture) {
                    Ok(play) => self.play = Some(play),
                    Err(wrong) => measured.wrong = Some(wrong),
                }
                self.measured = Some(measured);
            }
            None => {}
            Some(_) if self.play.is_none() => return self.next(),
            Some(0) => {
                let started = Instant::now();
                match &self.play {
                    Some(Play::Path(path)) => {
                        let (x, y) = path.first().copied().unwrap_or_default();
                        state.invoke_pressed(x, y, false);
                    }
                    Some(Play::Slide(row, values)) => {
                        app.invoke_control_slid(*row, values.first().copied().unwrap_or_default());
                    }
                    None => {}
                }
                if let Some(measured) = &mut self.measured {
                    measured.press = started.elapsed();
                }
                // The rows from here on are the gesture's.
                zyme_canvas::perf::kept();
            }
            Some(step) if step <= MOVES => {
                if step > 1
                    && let Some(measured) = &mut self.measured
                {
                    measured.gaps.push(gap);
                }
                match &self.play {
                    Some(Play::Path(path)) => {
                        let (x, y) = path.get(step).copied().unwrap_or_default();
                        state.invoke_moved(x, y);
                    }
                    Some(Play::Slide(row, values)) => {
                        app.invoke_control_slid(*row, values.get(step).copied().unwrap_or_default());
                    }
                    None => {}
                }
            }
            Some(step) if step == MOVES + 1 => {
                if let Some(measured) = &mut self.measured {
                    measured.gaps.push(gap);
                    measured.frames = zyme_canvas::perf::kept();
                }
                let started = Instant::now();
                match &self.play {
                    Some(Play::Path(_)) => state.invoke_released(),
                    Some(Play::Slide(row, _)) => app.invoke_control_released(*row),
                    None => {}
                }
                if let Some(measured) = &mut self.measured {
                    measured.release = started.elapsed();
                }
            }
            // A pause for the release's frame before the next gesture.
            Some(step) if step < MOVES + 1 + PAUSE => {}
            Some(_) => return self.next(),
        }
        self.tick += 1;
    }

    fn next(&mut self) {
        if let Some(measured) = self.measured.take() {
            self.done.borrow_mut().push(measured);
        }
        self.play = None;
        self.pass += 1;
        self.tick = 0;
    }

    /// A fresh session dealt from a deck of the one card, the opening's
    /// two placed, the card dealt and its front (a grid) taken, the tool
    /// set; what the gesture then plays.
    fn set_up(&self, app: &App, studio: &Rc<RefCell<Studio>>, gesture: Gesture) -> Result<Play, String> {
        let root = self.folder.join(format!("pass-{}", self.pass));
        let config = Config::at(root.join("io.json"), root.join("Zyme"));
        let (mut io, error) = config.join(SLUG, true);
        if let Some(e) = error {
            return Err(format!("settings: {e}"));
        }
        io.set_input(self.folder.join("in")).map_err(|e| e.to_string())?;
        io.set_output(root.join("out")).map_err(|e| e.to_string())?;
        let kit = Kit { cutter: stand_in, upscaler: no_upscaler, ..Kit::default() };
        let seed = 452 + self.pass as u64;
        // Two of the card, so the first dealt isn't the last; the
        // placement's gestures, a deck of Blur never dealt.
        let spec = [Line { id: gesture.card().unwrap_or("blur").to_owned(), copies: 2 }];
        let work = {
            let mut s = studio.borrow_mut();
            // The view's size, which the window told the last studio's
            // camera, carried over: it isn't told again.
            let (width, height) = s.canvas.camera.view();
            *s = Studio::new(Some(io), seed, kit);
            s.canvas.camera.set_view(width, height);
            s.greet = false;
            s.session = Session::new(&spec, seed);
            s.start()
        };
        crate::perform(app, studio, work);
        show(app, &studio.borrow());
        // Both of the opening's pictures placed, none stashed.
        app.invoke_tile_clicked(0);
        app.invoke_tile_clicked(1);
        app.invoke_tile_clicked(1);
        app.invoke_grid_confirmed();
        if gesture.card().is_some() {
            app.invoke_deck_pressed();
            for _ in 0..4 {
                if app.get_grid_open() {
                    if !app.get_grid_ready() {
                        app.invoke_tile_clicked(0);
                    }
                    app.invoke_grid_confirmed();
                } else if app.get_page_open() {
                    app.invoke_page_confirmed();
                }
            }
            let dealt = studio.borrow().dealt().map(|card| card.id);
            if dealt != gesture.card() {
                return Err(format!("dealt {dealt:?}"));
            }
        }
        let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
        let mut s = studio.borrow_mut();
        let play = match gesture {
            Gesture::Mask => {
                s.control(Input::Key('e'));
                largest(&mut s, "size")?;
                let rect = s.canvas.piece.layer_rect();
                if rect.x0 >= rect.x1 || rect.y0 >= rect.y1 {
                    return Err("no picture placed".to_owned());
                }
                let (x0, x1) = (rect.x0 as f32, rect.x1 as f32);
                let y = (rect.y0 + rect.y1) as f32 / 2.0;
                Play::Path(across(&s, (x0 + (x1 - x0) * 0.15, y - 40.0), (x0 + (x1 - x0) * 0.85, y + 40.0)))
            }
            Gesture::Brush(_) => {
                largest(&mut s, "size")?;
                Play::Path(across(&s, (w * 0.15, h * 0.45), (w * 0.85, h * 0.5)))
            }
            Gesture::Gwarp => {
                let path = line(w / 3.0, h / 3.0, w / 2.0, h / 2.0);
                Play::Path(path.into_iter().map(|(x, y)| s.canvas.camera.to_screen(x, y)).collect())
            }
            Gesture::Move | Gesture::Handle => {
                s.control(Input::Key('w'));
                let rect = s.canvas.grips().ok_or("no picture placed")?;
                let (x0, y0, x1, y1) = (rect.x0 as f32, rect.y0 as f32, rect.x1 as f32, rect.y1 as f32);
                let path = if gesture == Gesture::Move {
                    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    line(cx, cy, cx + (x1 - x0) / 5.0, cy + (y1 - y0) / 5.0)
                } else {
                    line(x1, y1, x1 - (x1 - x0) / 4.0, y1 - (y1 - y0) / 4.0)
                };
                Play::Path(path.into_iter().map(|(x, y)| s.canvas.camera.to_screen(x, y)).collect())
            }
            Gesture::Slider(_, key) => {
                let (row, min, max) = slider(&s, key)?;
                let values = (0..=MOVES)
                    .map(|step| {
                        let t = step as f32 / MOVES as f32;
                        let there = 1.0 - (2.0 * t - 1.0).abs();
                        min + (max - min) * there
                    })
                    .collect();
                Play::Slide(row, values)
            }
        };
        show(app, &s);
        Ok(play)
    }
}

/// The panel's row for slider `key`, its least and its most.
fn slider(studio: &Studio, key: &str) -> Result<(i32, f32, f32), String> {
    studio
        .panel()
        .controls
        .iter()
        .enumerate()
        .find_map(|(row, control)| match control {
            Control::Slider { key: k, min, max, .. } if *k == key => Some((row as i32, *min, *max)),
            _ => None,
        })
        .ok_or_else(|| format!("no {key} slider"))
}

/// Slider `key` set to its most, as the panel would.
fn largest(studio: &mut Studio, key: &'static str) -> Result<(), String> {
    let (_, _, max) = slider(studio, key)?;
    studio.control(Input::Slide { key, value: max });
    studio.control(Input::Release { key });
    Ok(())
}

/// `MOVES + 1` canvas points from `(x0, y0)` to `(x1, y1)`.
fn line(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<(f32, f32)> {
    (0..=MOVES)
        .map(|step| {
            let t = step as f32 / MOVES as f32;
            (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
        })
        .collect()
}

/// There and back, `MOVES + 1` screen points, as Z's strokes.
fn across(studio: &Studio, from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    let camera = &studio.canvas.camera;
    let there = line(from.0, from.1, to.0, to.1);
    let back = line(to.0, to.1, from.0, from.1 + (to.1 - from.1) * 2.0);
    there
        .into_iter()
        .step_by(2)
        .chain(back.into_iter().step_by(2).skip(1))
        .map(|(x, y)| camera.to_screen(x, y))
        .collect()
}

fn ms(duration: Duration) -> String {
    format!("{:.1}", duration.as_secs_f64() * 1000.0)
}

/// The `q` quantile of `sorted`.
fn quantile(sorted: &[Duration], q: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let at = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

impl Bench {
    /// The table, printed.
    pub fn report(&self) {
        let mut out = String::new();
        let _ = writeln!(out, "Deck benchmark, zyme-deck {}, {} × {}", env!("CARGO_PKG_VERSION"), SIZE.0, SIZE.1);
        let _ = writeln!(out, "{}", self.screen.says());
        let _ = writeln!(
            out,
            "{MOVES} moves a gesture, one a 1 ms tick; the gap is a move's whole cost. Milliseconds. {:.0} s in all.",
            self.started.elapsed().as_secs_f64()
        );
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| Gesture | Press | p50 | p95 | Max | Release | Frames | Stamp p95 | Preview p95 | Flatten p95 | Paint p95 | 60 fps |"
        );
        let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|---|---|---|");
        for measured in self.done.borrow().iter() {
            if let Some(wrong) = &measured.wrong {
                let _ = writeln!(out, "| {} | not played: {wrong} | | | | | | | | | | |", measured.name);
                continue;
            }
            let mut gaps = measured.gaps.clone();
            gaps.sort();
            let p95 = quantile(&gaps, 0.95);
            let phase = |of: fn(&zyme_canvas::perf::Tally) -> Duration| {
                let mut times: Vec<Duration> = measured.frames.iter().map(of).collect();
                times.sort();
                ms(quantile(&times, 0.95))
            };
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                measured.name,
                ms(measured.press),
                ms(quantile(&gaps, 0.5)),
                ms(p95),
                ms(gaps.last().copied().unwrap_or_default()),
                ms(measured.release),
                measured.frames.len(),
                phase(|tally| tally.stamp),
                phase(|tally| tally.preview),
                phase(|tally| tally.flatten),
                phase(|tally| tally.paint + tally.hand),
                if p95 <= BUDGET { "yes" } else { "no" }
            );
        }
        print!("{out}");
    }
}
