//! Terminal: a command line in the desktop language, Zyme's own since [316]
//! (`apps/terminal.md`). The emulation (escape codes, the grid, the
//! history, the PTY) is `alacritty_terminal`, Alacritty's core as a library;
//! what's here is the Slint front end: the grid drawn as runs of text
//! (`screen`), the theme's colours (`palette`), keys (`keys`) and the
//! pointer and wheel (`mouse`) turned into what programs read, and the
//! session they run in (`session`).
//!
//! `zyme-terminal` starts the person's shell; `zyme-terminal -e COMMAND
//! [ARGS…]` runs a command instead and closes with it. `ZYME_PERF=1`
//! prints each redraw's time on stderr; `--bench` and `--screenshot FILE` are
//! for measuring and checking it (`bench`).

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::Event;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::viewport_to_point;
use alacritty_terminal::vte::ansi::Rgb;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

mod bench;
mod keys;
mod mouse;
mod palette;
mod screen;
mod session;

use keys::{Mods, Shortcut};
use palette::Paint;
use session::{Session, Size};

slint::include_modules!();

/// The type's size the window opens at (foot's 10.5 pt at 96 dpi), and the
/// bounds Ctrl+= and Ctrl+- keep it in, a pixel a step.
const FONT_SIZE: f32 = 14.0;
const FONT_SMALLEST: f32 = 8.0;
const FONT_LARGEST: f32 = 40.0;

/// How far the wheel moves for one line: a notch (120) is three, as in
/// foot and Alacritty.
const WHEEL_PER_LINE: f32 = 40.0;

/// The title while the shell hasn't set one.
const TITLE: &str = "Terminal";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-terminal: {err}");
            ExitCode::FAILURE
        }
    }
}

/// `-e COMMAND [ARGS…]` from the arguments, or `None` for the person's shell.
fn command(args: impl IntoIterator<Item = String>) -> Option<(String, Vec<String>)> {
    let mut args = args.into_iter().skip_while(|arg| arg != "-e").skip(1);
    let program = args.next()?;
    Some((program, args.collect()))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    app.set_font_size(FONT_SIZE);
    app.set_heading(TITLE.into());

    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = bench::run_from(&args);
    let started = Instant::now();
    let (command, flood) = match run {
        bench::Run::Bench => {
            let flood = bench::flood_file()?;
            (Some(("cat".to_owned(), vec![flood.display().to_string()])), Some(flood))
        }
        _ => (command(args), None),
    };

    // 100 × 30 to start; the window's real room follows as it shows.
    let size = Size { columns: 100, lines: 30, ..cell_size(&app) };
    let weak = app.as_weak();
    let wake = move || {
        // Only fails once the event loop is gone, when there's nothing to draw.
        let _ = weak.upgrade_in_event_loop(|app| app.invoke_wake());
    };
    let session = Session::spawn(size, command, wake)?;
    let view = Rc::new(View::new(&app, session, run == bench::Run::Bench));
    View::wire(&view, &app);
    if run != bench::Run::Window {
        // The size it opens at on a desktop; Qt's offscreen platform gives a
        // window its own default.
        let (width, height) = (100.0 * app.get_cell_width() + 24.0, 30.0 * app.get_cell_height() + 24.0);
        app.window().set_size(slint::LogicalSize::new(width, height));
    }
    view.draw(&app);
    // Kept until the window closes.
    let _timer = match (run, flood) {
        (bench::Run::Bench, Some(flood)) => Some(bench::bench(&app, &view, started, flood)),
        (bench::Run::Screenshot { path, after }, _) => {
            bench::screenshot(&app, &view, path, after);
            None
        }
        _ => None,
    };
    app.run()?;
    Ok(())
}

/// A cell's size in whole pixels, as the emulator's replies give it.
fn cell_size(app: &App) -> Size {
    let px = |length: f32| length.round().clamp(1.0, f32::from(u16::MAX)) as u16;
    Size { columns: 0, lines: 0, cell_width: px(app.get_cell_width()), cell_height: px(app.get_cell_height()) }
}

/// What the pointer did (`Pointer.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Down,
    Up,
    Move,
    Cancel,
}

/// What the pointer's button is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    Nothing,
    /// Dragging out a selection.
    Selecting,
    /// Held down for a program that reads the pointer.
    Reported(mouse::Button),
}

/// The window's side of a session: the lines as last drawn, so a redraw
/// sets only the ones that changed.
struct View {
    app: slint::Weak<App>,
    session: RefCell<Session>,
    lines: Rc<VecModel<GridLine>>,
    shown: RefCell<Vec<Vec<screen::Run>>>,
    pressed: Cell<Pressed>,
    /// Wheel movement short of a line, kept for the next event.
    wheel_rest: Cell<f32>,
    perf: bool,
    /// `--bench`: the window stays when the command ends, and each redraw's
    /// time is kept.
    bench: bool,
    exited: Cell<Option<Instant>>,
    draws: RefCell<Vec<Duration>>,
}

impl View {
    fn new(app: &App, session: Session, bench: bool) -> View {
        let lines = Rc::new(VecModel::default());
        app.set_lines(ModelRc::from(Rc::clone(&lines) as Rc<dyn Model<Data = GridLine>>));
        View {
            app: app.as_weak(),
            session: RefCell::new(session),
            lines,
            shown: RefCell::new(Vec::new()),
            pressed: Cell::new(Pressed::Nothing),
            wheel_rest: Cell::new(0.0),
            perf: std::env::var_os("ZYME_PERF").is_some_and(|v| v != "0"),
            bench,
            exited: Cell::new(None),
            draws: RefCell::new(Vec::new()),
        }
    }

    /// Each callback holds the view, and the view only a weak handle on the
    /// window, so nothing keeps the window alive in a cycle.
    fn wire(view: &Rc<View>, app: &App) {
        let v = Rc::clone(view);
        app.on_wake(move || v.with_app(|app| v.draw(app)).unwrap_or(()));
        let v = Rc::clone(view);
        app.on_resized(move || v.with_app(|app| v.resize(app)).unwrap_or(()));
        let v = Rc::clone(view);
        app.on_focus_changed(move || v.with_app(|app| v.draw(app)).unwrap_or(()));
        let v = Rc::clone(view);
        app.on_key(move |text, held| v.with_app(|app| v.key(app, &text, &held)).unwrap_or(false));
        let v = Rc::clone(view);
        app.on_pointer(move |event, x, y| v.with_app(|app| v.pointer(app, &event, x, y)).unwrap_or(()));
        let v = Rc::clone(view);
        app.on_double_clicked(move |x, y| v.with_app(|app| v.select_word(app, x, y)).unwrap_or(()));
        let v = Rc::clone(view);
        app.on_wheel(move |delta, held, x, y| v.with_app(|app| v.wheel(app, delta, &held, x, y)).unwrap_or(false));
    }

    fn with_app<R>(&self, f: impl FnOnce(&App) -> R) -> Option<R> {
        self.app.upgrade().map(|app| f(&app))
    }

    /// Reads what the emulator said, then draws the lines that changed.
    fn draw(&self, app: &App) {
        let started = Instant::now();
        let events = self.session.borrow().inbox.take();
        for event in events {
            self.answer(app, event);
        }
        let frame = screen::frame(&self.session.borrow().term.lock(), app.get_focused());
        let built = started.elapsed();
        let mut shown = self.shown.borrow_mut();
        let mut changed = 0;
        if shown.len() == frame.lines.len() {
            for (index, (old, new)) in shown.iter_mut().zip(frame.lines).enumerate() {
                if *old != new {
                    self.lines.set_row_data(index, grid_line(&new));
                    *old = new;
                    changed += 1;
                }
            }
        } else {
            changed = frame.lines.len();
            self.lines.set_vec(frame.lines.iter().map(|line| grid_line(line)).collect::<Vec<_>>());
            *shown = frame.lines;
        }
        let cursor = frame.cursor;
        app.set_cursor_line(i32::try_from(cursor.line).unwrap_or(0));
        app.set_cursor_column(i32::try_from(cursor.column).unwrap_or(0));
        app.set_cursor_mark(match cursor.mark {
            screen::Mark::None => 0,
            screen::Mark::Beam => 1,
            screen::Mark::Underline => 2,
            screen::Mark::Hollow => 3,
        });
        if self.bench && changed > 0 && self.exited.get().is_none() {
            self.draws.borrow_mut().push(started.elapsed());
        }
        if self.perf && changed > 0 {
            eprintln!(
                "draw\t{changed} lines\tbuild {} µs\tset {} µs",
                built.as_micros(),
                (started.elapsed() - built).as_micros()
            );
        }
    }

    /// Something the emulator asked of the window.
    fn answer(&self, app: &App, event: Event) {
        let session = self.session.borrow();
        match event {
            Event::Title(title) => app.set_heading(title.into()),
            Event::ResetTitle => app.set_heading(TITLE.into()),
            Event::ClipboardStore(_, text) => app.invoke_copy_text(text.into()),
            Event::ClipboardLoad(_, format) => session.write(format(&app.invoke_paste_text()).into_bytes()),
            Event::ColorRequest(index, format) => session.write(format(colour(app, index)).into_bytes()),
            Event::PtyWrite(text) => session.write(text.into_bytes()),
            Event::TextAreaSizeRequest(format) => session.write(format(session.window_size()).into_bytes()),
            // The shell ended: so does the window, as foot's did.
            Event::ChildExit(_) | Event::Exit if self.bench => {
                if self.exited.get().is_none() {
                    self.exited.set(Some(Instant::now()));
                }
            }
            Event::ChildExit(_) | Event::Exit => {
                let _ = app.hide();
                let _ = slint::quit_event_loop();
            }
            Event::Bell | Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => {}
        }
    }

    /// The window's room or the type changed: the grid follows.
    fn resize(&self, app: &App) {
        let (columns, lines) =
            screen::fit(app.get_grid_width(), app.get_grid_height(), app.get_cell_width(), app.get_cell_height());
        self.session.borrow_mut().resize(Size { columns, lines, ..cell_size(app) });
        self.draw(app);
    }

    fn mode(&self) -> alacritty_terminal::term::TermMode {
        *self.session.borrow().term.lock().mode()
    }

    fn key(&self, app: &App, text: &str, held: &Held) -> bool {
        let mods = mods(held);
        if let Some(shortcut) = keys::shortcut(text, mods) {
            self.shortcut(app, shortcut);
            return true;
        }
        let Some(bytes) = keys::bytes(text, mods, self.mode()) else {
            return false;
        };
        self.send(app, bytes);
        true
    }

    /// Typed or pasted: to the program, the view back at the bottom.
    fn send(&self, app: &App, bytes: Vec<u8>) {
        let session = self.session.borrow();
        session.term.lock().scroll_display(Scroll::Bottom);
        session.write(bytes);
        drop(session);
        self.draw(app);
    }

    fn shortcut(&self, app: &App, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Copy => {
                if let Some(text) = self.session.borrow().term.lock().selection_to_string() {
                    app.invoke_copy_text(text.into());
                }
            }
            Shortcut::Paste => {
                let text = app.invoke_paste_text();
                if !text.is_empty() {
                    self.send(app, keys::paste(&text, self.mode()));
                }
            }
            Shortcut::PageUp | Shortcut::PageDown => {
                let scroll = if shortcut == Shortcut::PageUp { Scroll::PageUp } else { Scroll::PageDown };
                self.session.borrow().term.lock().scroll_display(scroll);
                self.draw(app);
            }
            Shortcut::NewWindow => {
                if let Err(err) = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
                    eprintln!("zyme-terminal: another window: {err}");
                }
            }
            Shortcut::Larger | Shortcut::Smaller | Shortcut::ActualSize => {
                let size = match shortcut {
                    Shortcut::Larger => app.get_font_size() + 1.0,
                    Shortcut::Smaller => app.get_font_size() - 1.0,
                    _ => FONT_SIZE,
                };
                app.set_font_size(size.clamp(FONT_SMALLEST, FONT_LARGEST));
                self.resize(app);
            }
        }
    }

    /// The cell under a point of the grid: its line and column on screen,
    /// and the point in the emulator's terms with the side of the cell.
    fn cell(&self, app: &App, x: f32, y: f32) -> (usize, usize, Point, Side) {
        let size = self.session.borrow().size();
        let (line, column, right) =
            screen::cell_at(x, y, app.get_cell_width(), app.get_cell_height(), size.columns, size.lines);
        let offset = self.session.borrow().term.lock().grid().display_offset();
        let point = viewport_to_point(offset, Point::new(line, Column(column)));
        (line, column, point, if right { Side::Right } else { Side::Left })
    }

    fn pointer(&self, app: &App, event: &Pointer, x: f32, y: f32) {
        let mods = mods(&event.held);
        let button = match event.button {
            0 => Some(mouse::Button::Left),
            1 => Some(mouse::Button::Middle),
            2 => Some(mouse::Button::Right),
            _ => None,
        };
        let kind = match event.kind {
            0 => Kind::Down,
            1 => Kind::Up,
            2 => Kind::Move,
            _ => Kind::Cancel,
        };
        let (line, column, point, side) = self.cell(app, x, y);
        let mode = self.mode();
        let held = self.pressed.get();
        // A program that reads the pointer has it, unless Shift is held or
        // a selection is under way.
        if mouse::reporting(mode, mods) && held != Pressed::Selecting {
            let act = match (kind, button) {
                (Kind::Down, Some(button)) => {
                    self.pressed.set(Pressed::Reported(button));
                    mouse::Act::Press(button)
                }
                (Kind::Up, Some(button)) => {
                    self.pressed.set(Pressed::Nothing);
                    mouse::Act::Release(button)
                }
                (Kind::Move, _) => {
                    mouse::Act::Motion(if let Pressed::Reported(button) = held { Some(button) } else { None })
                }
                _ => return,
            };
            if let Some(bytes) = mouse::report(act, line, column, mods, mode) {
                self.session.borrow().write(bytes);
            }
            return;
        }
        let session = self.session.borrow();
        match (kind, button) {
            (Kind::Down, Some(mouse::Button::Left)) => {
                self.pressed.set(Pressed::Selecting);
                session.term.lock().selection = Some(Selection::new(SelectionType::Simple, point, side));
            }
            (Kind::Move, _) if held == Pressed::Selecting => {
                if let Some(selection) = session.term.lock().selection.as_mut() {
                    selection.update(point, side);
                }
            }
            (Kind::Up | Kind::Cancel, _) if held != Pressed::Nothing => {
                self.pressed.set(Pressed::Nothing);
                // A click without a drag selects nothing.
                let mut term = session.term.lock();
                if term.selection.as_ref().is_some_and(Selection::is_empty) {
                    term.selection = None;
                }
            }
            _ => return,
        }
        drop(session);
        self.draw(app);
    }

    /// A double-click selects the word under it.
    fn select_word(&self, app: &App, x: f32, y: f32) {
        if mouse::reporting(self.mode(), Mods::default()) {
            return;
        }
        let (_, _, point, side) = self.cell(app, x, y);
        self.session.borrow().term.lock().selection = Some(Selection::new(SelectionType::Semantic, point, side));
        self.draw(app);
    }

    fn wheel(&self, app: &App, delta: f32, held: &Held, x: f32, y: f32) -> bool {
        let moved = self.wheel_rest.get() + delta / WHEEL_PER_LINE;
        let lines = moved.trunc();
        self.wheel_rest.set(moved - lines);
        if lines == 0.0 {
            return true;
        }
        let (line, column, ..) = self.cell(app, x, y);
        match mouse::wheel(lines as i32, line, column, mods(held), self.mode()) {
            mouse::Wheel::Send(bytes) => self.session.borrow().write(bytes),
            mouse::Wheel::Scroll(lines) => {
                self.session.borrow().term.lock().scroll_display(Scroll::Delta(lines));
                self.draw(app);
            }
        }
        true
    }
}

fn mods(held: &Held) -> Mods {
    Mods { shift: held.shift, control: held.control, alt: held.alt, meta: held.meta }
}

/// The colour a program asked for (OSC 4, 10, 11): the theme's for the
/// defaults, so vim can tell a light ground from a dark one.
fn colour(app: &App, index: usize) -> Rgb {
    let theme = app.global::<Theme>();
    let rgb = |c: slint::Color| Rgb { r: c.red(), g: c.green(), b: c.blue() };
    match index {
        256 => rgb(theme.get_ink()),
        257 => rgb(theme.get_ground()),
        _ => palette::xterm(u8::try_from(index).unwrap_or(15)),
    }
}

/// A line's runs as the window's model takes them.
fn grid_line(runs: &[screen::Run]) -> GridLine {
    let runs: Vec<Run> = runs
        .iter()
        .map(|run| {
            let (fg, fg_theme) = paint(run.look.fg);
            let (bg, bg_theme) = paint(run.look.bg);
            Run {
                column: i32::try_from(run.column).unwrap_or(i32::MAX),
                cells: i32::try_from(run.cells).unwrap_or(i32::MAX),
                text: run.text.as_str().into(),
                fg,
                fg_theme,
                bg,
                bg_theme,
                bold: run.look.bold,
                italic: run.look.italic,
                underline: run.look.underline,
                strike: run.look.strike,
                dim: run.look.dim,
            }
        })
        .collect();
    GridLine { runs: ModelRc::new(VecModel::from(runs)) }
}

/// A paint as `Run`'s colour and whose it is (`ui/app.slint`).
fn paint(paint: Paint) -> (slint::Color, i32) {
    match paint {
        Paint::Rgb(r, g, b) => (slint::Color::from_rgb_u8(r, g, b), 0),
        Paint::Ink => (slint::Color::default(), 1),
        Paint::Ground => (slint::Color::default(), 2),
        Paint::Clear => (slint::Color::default(), 3),
    }
}

#[cfg(test)]
mod tests;
