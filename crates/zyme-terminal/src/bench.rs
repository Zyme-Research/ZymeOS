//! Measuring and seeing the window without anyone at it: `--bench` floods
//! the terminal with a large file and then redraws the whole screen again
//! and again, printing the times (`apps/terminal.md` §6); `--screenshot
//! FILE` saves the window as a PNG after a wait (`--after SECONDS`, 2 by
//! default) and closes, for checking a program's screen (`-e vim …`).
//! Both open a real window; with `QT_QPA_PLATFORM=offscreen` they need no
//! display.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Processor;
use slint::{ComponentHandle, Timer, TimerMode};

use crate::{App, View};

/// What a run is for.
#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    /// An ordinary window.
    Window,
    /// The window saved to `path` after `after`, then closed.
    Screenshot { path: PathBuf, after: Duration },
    /// The flood and the redraws, timed.
    Bench,
}

/// The run the arguments ask for; only those before `-e` count, the rest
/// are the command's.
pub fn run_from(args: &[String]) -> Run {
    let ours: Vec<&str> = args.iter().map(String::as_str).take_while(|arg| *arg != "-e").collect();
    if ours.contains(&"--bench") {
        return Run::Bench;
    }
    let after = |name: &str| ours.iter().position(|arg| *arg == name).and_then(|i| ours.get(i + 1));
    match after("--screenshot") {
        Some(path) => Run::Screenshot {
            path: PathBuf::from(path),
            after: after("--after")
                .and_then(|s| s.parse().ok())
                .map_or(Duration::from_secs(2), Duration::from_secs_f32),
        },
        None => Run::Window,
    }
}

/// Lines of the flood: 100 columns of text, every fourth with a colour or
/// two, as a build log or `ls --color` gives.
pub const FLOOD_LINES: usize = 100_000;

/// Writes the flood to a file of its own, for `cat`.
pub fn flood_file() -> io::Result<PathBuf> {
    let path = std::env::temp_dir().join(format!("zyme-terminal-bench-{}.txt", std::process::id()));
    let mut out = BufWriter::new(File::create(&path)?);
    for n in 0..FLOOD_LINES {
        if n % 4 == 0 {
            writeln!(
                out,
                "\x1b[3{}m{n:>8}\x1b[0m compiling crate number {n} of a very large workspace \x1b[1mok\x1b[0m ........",
                n % 8
            )?;
        } else {
            writeln!(
                out,
                "{n:>8} the quick brown fox jumps over the lazy dog, then again, and again, until line's end."
            )?;
        }
    }
    out.flush()?;
    Ok(path)
}

/// p50, p95 and the slowest, in milliseconds.
fn spread(mut times: Vec<Duration>) -> String {
    if times.is_empty() {
        return "none".to_owned();
    }
    times.sort();
    let at = |q: f64| times[((times.len() - 1) as f64 * q).round() as usize].as_secs_f64() * 1000.0;
    format!("p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms ({} frames)", at(0.5), at(0.95), at(1.0), times.len())
}

/// Saves the window as a PNG, and says how long painting it took.
fn save(app: &App, path: &Path) -> Result<Duration, String> {
    let started = Instant::now();
    let shot = app.window().take_snapshot().map_err(|err| err.to_string())?;
    let painted = started.elapsed();
    let file = File::create(path).map_err(|err| err.to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), shot.width(), shot.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|err| err.to_string())?;
    writer.write_image_data(shot.as_bytes()).map_err(|err| err.to_string())?;
    Ok(painted)
}

/// After `after`, the window to `path`, then quit.
pub fn screenshot(app: &App, view: &Rc<View>, path: PathBuf, after: Duration) {
    let weak = app.as_weak();
    let view = Rc::clone(view);
    Timer::single_shot(after, move || {
        // A snapshot paints, and painting runs timers: not from inside one.
        let _ = slint::spawn_local(async move {
            if let Some(app) = weak.upgrade() {
                view.draw(&app);
                match save(&app, &path) {
                    Ok(painted) => {
                        let runs: usize = view.shown.borrow().iter().map(Vec::len).sum();
                        let ms = painted.as_secs_f64() * 1000.0;
                        println!("{} ({runs} runs, painted in {ms:.1} ms)", path.display());
                    }
                    Err(err) => eprintln!("zyme-terminal: screenshot: {err}"),
                }
            }
            let _ = slint::quit_event_loop();
        });
    });
}

/// Waits for the flood's `cat` to end, then times full-screen redraws and
/// prints both. The timer it returns runs until then; keep it.
pub fn bench(app: &App, view: &Rc<View>, started: Instant, flood: PathBuf) -> Timer {
    let weak = app.as_weak();
    let view = Rc::clone(view);
    let timer = Timer::default();
    let mut done = false;
    timer.start(TimerMode::Repeated, Duration::from_millis(5), move || {
        let (Some(app), Some(ended)) = (weak.upgrade(), view.exited.get()) else {
            return;
        };
        if std::mem::replace(&mut done, true) {
            return;
        }
        let mb = std::fs::metadata(&flood).map_or(0.0, |file| file.len() as f64 / 1e6);
        let _ = std::fs::remove_file(&flood);
        let flood_time = ended - started;
        let draws = view.draws.take();
        println!("zyme-terminal --bench");
        println!("  grid: {} × {} cells", view.session.borrow().size().columns, view.session.borrow().size().lines);
        println!(
            "  flood: cat of {FLOOD_LINES} lines ({mb:.1} MB) in {:.0} ms, {:.1} MB/s, {} redraws",
            flood_time.as_secs_f64() * 1000.0,
            mb / flood_time.as_secs_f64(),
            draws.len()
        );
        println!("  flood redraw (rows to model): {}", spread(draws));
        // Snapshots paint, and painting runs timers: not from inside one.
        let view = Rc::clone(&view);
        let _ = slint::spawn_local(async move {
            for (name, fill) in
                [("blank screen", Fill::Blank), ("a colour a line", Fill::Lines), ("a colour a cell", Fill::Cells)]
            {
                let (set, paint) = full_screen(&app, &view, fill);
                println!("  full-screen redraw, {name}: rows to model {}", spread(set));
                println!("  full-screen redraw, {name}: paint (Qt grab) {}", spread(paint));
            }
            let _ = slint::quit_event_loop();
        });
    });
    timer
}

/// What a full screen is filled with: nothing (the paint's floor), text in
/// one colour a line (a log, `ls`: 30 runs), or a colour a cell (the worst
/// case: 3,000 runs, each its own element).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fill {
    Blank,
    Lines,
    Cells,
}

/// Every line of the screen changed, 60 times: a new screen into the
/// emulator, then the rows to the model, timed, then the whole window
/// painted (a snapshot, which paints everything), timed.
fn full_screen(app: &App, view: &View, fill: Fill) -> (Vec<Duration>, Vec<Duration>) {
    let mut parser: Processor = Processor::new();
    let size = view.session.borrow().size();
    let (mut set, mut paint) = (Vec::new(), Vec::new());
    for frame in 0..60 {
        let mut screen = String::from("\x1b[H\x1b[2J");
        for line in 0..size.lines {
            for column in 0..size.columns {
                let c = char::from(b'!' + ((frame + line + column) % 90) as u8);
                match fill {
                    Fill::Blank => {}
                    Fill::Lines if column == 0 => screen.push_str(&format!("\x1b[3{}m{c}", (frame + line) % 8)),
                    Fill::Lines => screen.push(c),
                    Fill::Cells => screen.push_str(&format!("\x1b[3{}m{c}", (frame + line + column) % 8)),
                }
            }
            if line + 1 < size.lines && fill != Fill::Blank {
                screen.push_str("\r\n");
            }
        }
        parser.advance(&mut *view.session.borrow().term.lock(), screen.as_bytes());
        let started = Instant::now();
        view.draw(app);
        set.push(started.elapsed());
        let started = Instant::now();
        let _ = app.window().take_snapshot();
        paint.push(started.elapsed());
    }
    (set, paint)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_run_from_the_arguments() {
        assert_eq!(run_from(&args(&[])), Run::Window);
        assert_eq!(run_from(&args(&["--bench"])), Run::Bench);
        assert_eq!(
            run_from(&args(&["--screenshot", "a.png", "--after", "0.5", "-e", "vim"])),
            Run::Screenshot { path: PathBuf::from("a.png"), after: Duration::from_millis(500) }
        );
        assert_eq!(
            run_from(&args(&["--screenshot", "a.png"])),
            Run::Screenshot { path: PathBuf::from("a.png"), after: Duration::from_secs(2) }
        );
        assert_eq!(run_from(&args(&["-e", "prog", "--bench"])), Run::Window, "the command's own arguments");
    }

    #[test]
    fn the_spread_of_times() {
        assert_eq!(spread(vec![]), "none");
        let times = (1..=100).map(Duration::from_millis).collect();
        assert_eq!(spread(times), "p50 51.00 ms, p95 95.00 ms, max 100.00 ms (100 frames)");
    }
}
