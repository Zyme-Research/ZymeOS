//! Z's timings (`core/performance.md`): the timing log `ZYME_PERF=1` writes,
//! and `zyme-z --bench`, scripted gestures on generated documents with
//! their frame times printed as a table and written beside the log.
//!
//! The log's rows are `zyme_canvas::perf`'s: one per drawn frame (a pan's
//! too) and (Z's own) per press and release, into
//! `~/.cache/zyme/perf/z-<YYYYMMDD-HHMMSS>.tsv`, one file per launch.
//!
//! The benchmark opens Z's own window, wired as ever, and plays each
//! gesture through `CanvasState`'s callbacks, the ones the view calls: a
//! press, `MOVES` moves, a release. A 1 ms timer sends one move a tick, so
//! moves come as fast as Z takes them: a tick's gap after a move is the
//! move's whole cost (stamping, and for the move a paced frame falls on,
//! the frame, the image set on the window and the backend painting it), as
//! `frame_times_at_4096` measures. Beside it, Z's own work per move, from
//! the timing rows. With no display it runs on Qt offscreen, and says so.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbaImage;
use slint::{ComponentHandle, LogicalSize, Timer, TimerMode};
use zyme_canvas::camera::NavKey;
use zyme_canvas::perf as timing;
use zyme_canvas::{Kind, Stencil, Tool};
use zyme_format::Adjust;

use crate::{App, CanvasState, Studio, redraw, show, show_camera};

/// The command-line switch.
pub const FLAG: &str = "--bench";

/// The environment switch for the timing log.
const SWITCH: &str = "ZYME_PERF";

/// Moves per gesture.
const MOVES: usize = 120;

/// Ticks the window is left to settle before the first gesture (its size,
/// the camera's fit), and before each gesture after its document is made.
const SETTLE: usize = 200;
const PAUSE: usize = 20;

/// The documents' sides.
const SIDES: [u32; 2] = [2048, 4096];

/// The window, in logical pixels: `frame_times_at_4096`'s.
const WINDOW: (f32, f32) = (1600.0, 1000.0);

/// A frame at 60 frames a second (`core/performance.md`, rule 1).
const BUDGET: Duration = Duration::from_micros(16_667);

/// Where the timing log and the benchmark's tables go:
/// `~/.cache/zyme/perf` (the platform's cache folder).
fn folder() -> Option<PathBuf> {
    dirs::cache_dir().map(|cache| cache.join("zyme").join("perf"))
}

/// A file in `folder()` named `<stem>-<stamp>.<extension>`, the stamp moved
/// on if it's taken.
fn file(stem: &str, extension: &str) -> Option<PathBuf> {
    let dir = folder()?;
    let stamp =
        zyme_io::unclaimed(&zyme_io::stamp_now(), |stamp| dir.join(format!("{stem}-{stamp}.{extension}")).exists());
    Some(dir.join(format!("{stem}-{stamp}.{extension}")))
}

/// Opens the timing log if `ZYME_PERF` is set (and isn't `0`), and says
/// where on stderr.
pub fn open_log() {
    if !std::env::var(SWITCH).is_ok_and(|on| !on.is_empty() && on != "0") {
        return;
    }
    let Some(path) = file("z", "tsv") else {
        eprintln!("zyme-z: {SWITCH}: no cache folder, so no timing log");
        return;
    };
    match timing::open_log(&path) {
        Ok(()) => eprintln!("zyme-z: timing log at {}", path.display()),
        Err(e) => eprintln!("zyme-z: {SWITCH}: couldn't write {}: {e}", path.display()),
    }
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
    /// Before the platform starts: offscreen as asked, or, on Linux with
    /// neither Wayland nor X11, Qt offscreen in place of a display.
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
        // Nothing is typed offscreen and no dialog shows, so no platform
        // theme or input method: a theme like `gtk3` opens a display of its
        // own (and Qt ends the process when there's none), and fcitx's
        // plugin crashes in Qt's teardown at exit.
        for var in ["QT_QPA_PLATFORMTHEME", "QT_IM_MODULE"] {
            // SAFETY: as above.
            unsafe { std::env::remove_var(var) };
        }
        screen
    }

    /// The table's line on what was measured.
    fn says(self) -> &'static str {
        match self {
            Screen::Window => "On screen: a real Z window, so the backend's paint and the compositor are measured.",
            Screen::Offscreen { asked: true } => {
                "Qt offscreen (QT_QPA_PLATFORM=offscreen): Z and Qt's paint are measured; the compositor and the screen are not."
            }
            Screen::Offscreen { asked: false } => {
                "No display, so Qt offscreen: Z and Qt's paint are measured; the compositor and the screen are not."
            }
        }
    }
}

/// What a gesture does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Brush(Kind),
    /// A brush with a mask tip ([185]): `tip`'s 512² noise.
    Tip(Kind),
    /// Erase as large and as soft as it goes ([286]): `LARGE` screen
    /// pixels across at full softness, its dabs the default spacing apart.
    Large,
    /// A brush at the largest size it goes to ([400], `MAX_SIZE`), or
    /// `ZYME_BENCH_SIZE`'s, at its tool's own settings otherwise; with
    /// `tip`'s mask when the flag is set (Blur and Erase).
    Huge(Kind, bool),
    Move,
    Resize,
    Pan,
}

impl Gesture {
    /// A stroke of every brush that works the pixels (the mask Brush paints
    /// only a mask), Blur and Erase again with a mask tip, Erase at its
    /// 300 px and softest, every one again at the largest size (round, then
    /// Blur and Erase with the mask tip), then Move's three.
    const ALL: [Gesture; 16] = [
        Gesture::Brush(Kind::Blur),
        Gesture::Brush(Kind::Noise),
        Gesture::Brush(Kind::Erase),
        Gesture::Brush(Kind::Smudge),
        Gesture::Tip(Kind::Blur),
        Gesture::Tip(Kind::Erase),
        Gesture::Large,
        Gesture::Huge(Kind::Blur, false),
        Gesture::Huge(Kind::Noise, false),
        Gesture::Huge(Kind::Erase, false),
        Gesture::Huge(Kind::Smudge, false),
        Gesture::Huge(Kind::Blur, true),
        Gesture::Huge(Kind::Erase, true),
        Gesture::Move,
        Gesture::Resize,
        Gesture::Pan,
    ];

    fn name(self) -> &'static str {
        match self {
            Gesture::Brush(kind) => crate::tools::name(kind),
            Gesture::Tip(Kind::Blur) => "Blur tip",
            Gesture::Tip(_) => "Erase tip",
            Gesture::Large => "Erase big",
            Gesture::Huge(Kind::Blur, false) => "Blur top",
            Gesture::Huge(Kind::Noise, _) => "Noise top",
            Gesture::Huge(Kind::Smudge, _) => "Smudge top",
            Gesture::Huge(Kind::Blur, true) => "Blur tip top",
            Gesture::Huge(_, false) => "Erase top",
            Gesture::Huge(_, true) => "Erase tip top",
            Gesture::Move => "Move",
            Gesture::Resize => "Resize",
            Gesture::Pan => "Pan",
        }
    }

    /// Its path, from the press, on a canvas `side` square under the
    /// camera as it is: `MOVES + 1` screen points. A brush goes across the
    /// middle 70% and back; Move drags the layer down and right by a fifth; Resize
    /// drags its bottom right corner a quarter in; a pan drags the view
    /// 400 px across.
    fn path(self, studio: &Studio, side: u32) -> Vec<(f32, f32)> {
        let side = side as f32;
        let camera = &studio.canvas.camera;
        let along = |from: (f32, f32), to: (f32, f32)| -> Vec<(f32, f32)> {
            (0..=MOVES)
                .map(|step| {
                    let t = step as f32 / MOVES as f32;
                    (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
                })
                .collect()
        };
        let on_canvas = |from: (f32, f32), to: (f32, f32)| {
            along(from, to).into_iter().map(|(x, y)| camera.to_screen(x, y)).collect()
        };
        match self {
            Gesture::Brush(_) | Gesture::Tip(_) | Gesture::Large | Gesture::Huge(..) => {
                // There and back, about 10 screen px a move at the fit.
                let there: Vec<(f32, f32)> = on_canvas((side * 0.15, side * 0.45), (side * 0.85, side * 0.5));
                let back: Vec<(f32, f32)> = on_canvas((side * 0.85, side * 0.5), (side * 0.15, side * 0.55));
                there.into_iter().step_by(2).chain(back.into_iter().step_by(2).skip(1)).collect()
            }
            Gesture::Move => on_canvas((side * 0.5, side * 0.5), (side * 0.7, side * 0.6)),
            Gesture::Resize => on_canvas((side, side), (side * 0.75, side * 0.75)),
            Gesture::Pan => {
                let (x, y) = camera.to_screen(side * 0.5, side * 0.5);
                along((x, y), (x + 400.0, y + 150.0))
            }
        }
    }

    /// The press started what the gesture is: else what it started.
    fn started(self, studio: &Studio) -> Option<String> {
        let doing = studio.canvas.doing();
        let meant = match self {
            Gesture::Brush(kind) | Gesture::Tip(kind) | Gesture::Huge(kind, _) => {
                studio.canvas.stroking() && doing == format!("{kind:?}").to_lowercase()
            }
            Gesture::Large => studio.canvas.stroking() && doing == "erase",
            Gesture::Move => doing == "move",
            Gesture::Resize => doing == "resize",
            Gesture::Pan => doing == "pan",
        };
        (!meant).then_some(doing)
    }
}

/// `ZYME_BENCH_SPACING`: the revealing brushes' spacing for a run, in %
/// of the size, in place of their default: how the 1% end is measured
/// ([286]). The table says so.
const SPACING: &str = "ZYME_BENCH_SPACING";

/// The spacing a run was asked for, as a share of the size.
fn spacing() -> Option<f32> {
    let percent: f32 = std::env::var(SPACING).ok()?.parse().ok()?;
    Some((percent / 100.0).clamp(zyme_canvas::MIN_SPACING, zyme_canvas::MAX_SPACING))
}

/// The large soft Erase's size ([286]): the Size slider's top until
/// [400], kept so its row reads against the earlier runs.
const LARGE: f32 = 300.0;

/// `ZYME_BENCH_SIZE`: the "top" rows' size for a run, in screen pixels,
/// in place of the largest: how the cap was measured ([400]), up to
/// 1000, past the cap, so the rows behind it can be run again. The table
/// says so.
const SIZE: &str = "ZYME_BENCH_SIZE";

/// The "top" rows' size: the largest a brush goes on screen (the Size
/// slider's top, `MAX_SIZE`), unless a run asked for another.
fn huge() -> f32 {
    std::env::var(SIZE)
        .ok()
        .and_then(|size| size.parse::<f32>().ok())
        .map_or(zyme_canvas::MAX_SIZE, |size| size.clamp(zyme_canvas::MIN_SIZE, 1000.0))
}

/// The mask tip's rows' tip ([185]): a 512² mask of noise, as the brush
/// designer's default size, at the bench's brush sizes and spacing.
fn tip() -> Arc<Stencil> {
    let mut rng = fastrand::Rng::with_seed(512);
    let data = (0..512 * 512).map(|_| rng.u16(..)).collect();
    Arc::new(Stencil::new("noise", zyme_brush::Mask { width: 512, height: 512, data }))
}

/// A generated document: noise, opaque, `side` square, and on it an HSL
/// adjustment, or none.
#[derive(Clone, Copy, Debug)]
struct Doc {
    side: u32,
    hsl: bool,
}

impl Doc {
    fn name(self) -> String {
        format!("{0}×{0} {1}", self.side, if self.hsl { "HSL" } else { "plain" })
    }
}

/// One gesture's numbers.
struct Measured {
    gesture: Gesture,
    doc: Doc,
    zoom: f32,
    press: Duration,
    release: Duration,
    /// The gap after each move.
    gaps: Vec<Duration>,
    /// Z's own work per timing row (frames, and a pan's moves).
    work: Vec<Duration>,
    /// What the press started, if it wasn't the gesture.
    wrong: Option<String>,
}

/// The benchmark under way: a gesture at a time, a tick at a time.
struct Run {
    passes: Vec<(Doc, Gesture)>,
    pass: usize,
    tick: usize,
    settled: usize,
    noise: Option<(u32, RgbaImage)>,
    path: Vec<(f32, f32)>,
    last: Instant,
    measured: Option<Measured>,
    done: Rc<RefCell<Vec<Measured>>>,
}

/// The results, filled as the benchmark runs; `report` reads them after
/// the event loop ends.
pub struct Bench {
    screen: Screen,
    done: Rc<RefCell<Vec<Measured>>>,
    started: Instant,
    _timer: Timer,
}

/// Starts the benchmark on Z's window: every gesture on every document,
/// then the event loop ends.
pub fn start(app: &App, studio: &Rc<RefCell<Studio>>, screen: Screen) -> Bench {
    println!("Z benchmark: please don't touch the Z window while it runs (a minute or two).");
    timing::switch_on();
    timing::keep(true);
    app.window().set_size(LogicalSize::new(WINDOW.0, WINDOW.1));
    {
        let mut s = studio.borrow_mut();
        s.status = "Benchmark running: please don't touch this window.".to_owned();
        show(app, &mut s);
    }
    let passes = SIDES
        .iter()
        .flat_map(|&side| [false, true].map(|hsl| Doc { side, hsl }))
        .flat_map(|doc| Gesture::ALL.map(|gesture| (doc, gesture)))
        .collect();
    let done = Rc::new(RefCell::new(Vec::new()));
    let mut run = Run {
        passes,
        pass: 0,
        tick: 0,
        settled: 0,
        noise: None,
        path: Vec::new(),
        last: Instant::now(),
        measured: None,
        done: Rc::clone(&done),
    };
    let (weak, studio) = (app.as_weak(), Rc::clone(studio));
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(1), move || {
        if let Some(app) = weak.upgrade() {
            run.tick(&app, &studio);
        }
    });
    Bench { screen, done, started: Instant::now(), _timer: timer }
}

impl Run {
    fn tick(&mut self, app: &App, studio: &Rc<RefCell<Studio>>) {
        let gap = self.last.elapsed();
        self.last = Instant::now();
        if self.settled < SETTLE {
            self.settled += 1;
            return;
        }
        let Some(&(doc, gesture)) = self.passes.get(self.pass) else {
            let _ = slint::quit_event_loop();
            return;
        };
        let state = app.global::<CanvasState>();
        let moving = self.tick.checked_sub(PAUSE + 1);
        match moving {
            // The document, fresh for each gesture, then a pause to paint it.
            None if self.tick == 0 => self.make(app, studio, doc),
            None => {}
            // The press.
            Some(0) => {
                {
                    let mut s = studio.borrow_mut();
                    if gesture == Gesture::Pan {
                        s.canvas.hand.key(NavKey::Space, true);
                    } else {
                        let tool = match gesture {
                            Gesture::Brush(kind) | Gesture::Tip(kind) | Gesture::Huge(kind, _) => kind,
                            Gesture::Large => Kind::Erase,
                            _ => Kind::Move,
                        };
                        let tip = matches!(gesture, Gesture::Tip(_) | Gesture::Huge(_, true)).then(tip);
                        s.canvas.set_tip(tool, tip);
                        // Each gesture at its tool's own settings, but the
                        // large soft Erase.
                        let settings = s.canvas.settings_of_mut(tool);
                        *settings = Tool::defaults(tool);
                        match gesture {
                            Gesture::Large => (settings.size, settings.softness) = (LARGE, 1.0),
                            Gesture::Huge(..) => settings.size = huge(),
                            _ => {}
                        }
                        if let Some(spacing) = spacing() {
                            settings.spacing = spacing;
                        }
                        s.choose_tool(tool);
                    }
                    self.path = gesture.path(&s, doc.side);
                }
                let (x, y) = self.path[0];
                let pressed = Instant::now();
                state.invoke_pressed(x, y, false);
                let press = pressed.elapsed();
                let s = studio.borrow();
                self.measured = Some(Measured {
                    gesture,
                    doc,
                    zoom: s.canvas.camera.zoom(),
                    press,
                    release: Duration::ZERO,
                    gaps: Vec::with_capacity(MOVES),
                    work: Vec::with_capacity(MOVES),
                    wrong: gesture.started(&s),
                });
                drop(timing::kept());
                self.last = Instant::now();
            }
            // A move, and the gap after the one before.
            Some(step) => {
                let Some(measured) = self.measured.as_mut() else { return };
                if step > 1 {
                    measured.gaps.push(gap);
                }
                if let Some(&(x, y)) = self.path.get(step) {
                    state.invoke_moved(x, y);
                } else {
                    // The release, once the last move's gap is in.
                    measured.work.extend(timing::kept().iter().map(timing::Tally::work));
                    let released = Instant::now();
                    state.invoke_released();
                    measured.release = released.elapsed();
                    studio.borrow_mut().canvas.hand.key(NavKey::Space, false);
                    drop(timing::kept());
                    self.done.borrow_mut().extend(self.measured.take());
                    self.pass += 1;
                    self.tick = 0;
                    self.last = Instant::now();
                    return;
                }
            }
        }
        self.tick += 1;
    }

    /// A new piece `doc.side` square with one opaque layer of noise (made
    /// once for each side), and the HSL on it if `doc.hsl`, shown.
    fn make(&mut self, app: &App, studio: &Rc<RefCell<Studio>>, doc: Doc) {
        if self.noise.as_ref().is_none_or(|(side, _)| *side != doc.side) {
            let mut rng = fastrand::Rng::with_seed(u64::from(doc.side));
            let pixels =
                RgbaImage::from_fn(doc.side, doc.side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
            self.noise = Some((doc.side, pixels));
        }
        let Some((_, pixels)) = &self.noise else { return };
        let mut s = studio.borrow_mut();
        // Not `make_new`: New would remember the size.
        s.canvas.clear((doc.side, doc.side));
        s.canvas.piece.place("noise".to_owned(), pixels.clone(), String::new());
        if doc.hsl {
            if let Some(layer) = s.canvas.piece.layer_mut() {
                layer.props.adjust = Adjust::hsl(40.0, -30.0, 10.0);
            }
            let bounds = s.canvas.piece.bounds();
            s.canvas.piece.touch(bounds);
        }
        redraw(app, &mut s.canvas);
        show(app, &mut s);
        show_camera(app, &mut s.canvas);
        drop(timing::kept());
    }
}

impl Bench {
    /// Prints the table and writes it beside the timing log.
    pub fn report(self, app: &App) {
        let size = app.window().size().to_logical(app.window().scale_factor());
        let table = table(&self.done.borrow(), self.screen, (size.width, size.height), self.started.elapsed());
        print!("{table}");
        match file("z-bench", "txt") {
            Some(path) => match std::fs::create_dir_all(path.parent().unwrap_or(&path))
                .and_then(|()| std::fs::write(&path, &table))
            {
                Ok(()) => println!("Written to {}", path.display()),
                Err(e) => eprintln!("zyme-z: couldn't write {}: {e}", path.display()),
            },
            None => eprintln!("zyme-z: no cache folder, so the table wasn't written"),
        }
    }
}

/// The `q` quantile of `times` (nearest rank, sorted in place).
fn quantile(times: &mut [Duration], q: f64) -> Duration {
    times.sort_unstable();
    let last = times.len().saturating_sub(1);
    times.get((last as f64 * q).round() as usize).copied().unwrap_or_default()
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

/// The machine: its processor (on Linux) and how many threads it runs.
fn machine() -> String {
    let threads = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find_map(|line| line.strip_prefix("model name").and_then(|rest| rest.split_once(':')))
                .map(|(_, name)| name.trim().to_owned())
        })
        .unwrap_or_else(|| std::env::consts::ARCH.to_owned());
    format!("{cpu}, {threads} threads")
}

/// The benchmark's table, as printed and written.
fn table(done: &[Measured], screen: Screen, window: (f32, f32), took: Duration) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Z benchmark (zyme-z {}), {} UTC", env!("CARGO_PKG_VERSION"), zyme_io::stamp_now());
    let _ = writeln!(out, "{}", screen.says());
    if let Some(spacing) = spacing() {
        let _ = writeln!(out, "{SPACING}: every revealing brush's dabs {:.0}% of its size apart.", spacing * 100.0);
    }
    if std::env::var_os(SIZE).is_some() {
        let _ = writeln!(out, "{SIZE}: the \"top\" rows are {:.0} px on screen.", huge());
    }
    let _ = writeln!(
        out,
        "Machine: {}. Window {:.0} × {:.0}. Took {:.0} s.",
        machine(),
        window.0,
        window.1,
        took.as_secs_f64()
    );
    let _ = writeln!(
        out,
        "Per move ({MOVES} a gesture, sent as fast as Z takes them): the gap to the next, its whole cost. \"Z\": Z's own work per frame. 60 fps: p95 within {} ms.",
        ms(BUDGET)
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{:<14} {:<16} {:>5} {:>9} {:>8} {:>8} {:>8} {:>8} {:>8} {:>10} {:>6}",
        "gesture",
        "document",
        "zoom",
        "press ms",
        "p50 ms",
        "p95 ms",
        "max ms",
        "Z p50",
        "Z p95",
        "release ms",
        "60fps"
    );
    for measured in done {
        let mut gaps = measured.gaps.clone();
        let mut work = measured.work.clone();
        let p95 = quantile(&mut gaps, 0.95);
        let _ = write!(
            out,
            "{:<14} {:<16} {:>4.0}% {:>9} {:>8} {:>8} {:>8} {:>8} {:>8} {:>10} {:>6}",
            measured.gesture.name(),
            measured.doc.name(),
            measured.zoom * 100.0,
            ms(measured.press),
            ms(quantile(&mut gaps, 0.5)),
            ms(p95),
            ms(quantile(&mut gaps, 1.0)),
            ms(quantile(&mut work, 0.5)),
            ms(quantile(&mut work, 0.95)),
            ms(measured.release),
            if !gaps.is_empty() && p95 <= BUDGET { "yes" } else { "no" },
        );
        if let Some(wrong) = &measured.wrong {
            let _ = write!(out, "  (the press started {wrong})");
        }
        let _ = writeln!(out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantiles_take_the_nearest_rank() {
        let mut times: Vec<Duration> = (1..=100).rev().map(Duration::from_millis).collect();
        assert_eq!(quantile(&mut times, 0.5), Duration::from_millis(51));
        assert_eq!(quantile(&mut times, 0.95), Duration::from_millis(95));
        assert_eq!(quantile(&mut times, 1.0), Duration::from_millis(100));
        assert_eq!(quantile(&mut [], 0.5), Duration::ZERO);
    }

    #[test]
    fn the_table_has_a_row_a_gesture_and_says_how_it_was_drawn() {
        let measured = Measured {
            gesture: Gesture::Brush(Kind::Erase),
            doc: Doc { side: 2048, hsl: true },
            zoom: 0.43,
            press: Duration::from_millis(3),
            release: Duration::from_millis(40),
            gaps: vec![Duration::from_millis(10); MOVES],
            work: vec![Duration::from_millis(2); MOVES],
            wrong: None,
        };
        let table = table(&[measured], Screen::Offscreen { asked: false }, WINDOW, Duration::from_secs(60));
        assert!(table.contains("No display, so Qt offscreen"));
        let row = table.lines().last().expect("a row");
        assert!(row.starts_with("Erase          2048×2048 HSL"), "{row}");
        assert!(row.ends_with("yes"), "{row}");
        assert_eq!(Gesture::ALL.len() * SIDES.len() * 2, 64, "every gesture on every document");
    }

    /// Every gesture's path is a press and `MOVES` moves.
    #[test]
    fn every_path_is_a_press_and_its_moves() {
        let studio = Studio::new(None, crate::size::Remembered::open(None));
        for gesture in Gesture::ALL {
            assert_eq!(gesture.path(&studio, 2048).len(), MOVES + 1, "{gesture:?}");
        }
    }
}
