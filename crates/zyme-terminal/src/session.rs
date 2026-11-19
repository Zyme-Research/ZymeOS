//! The shell and its emulator: `alacritty_terminal`'s `Term` (escape codes,
//! the grid, scrollback), its PTY and the thread that reads it. The window
//! only ever locks the `Term` to draw it or change it; everything the
//! emulator wants of the window (a redraw, a title, a reply) comes through
//! the [`Inbox`], and one call of `wake` asks the UI thread to look.

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, Notify, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, Msg, Notifier};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::tty::{self, Options, Shell};

/// How far back the history goes, in lines (foot's default is 1000; this is
/// alacritty's, and a line costs a few hundred bytes).
pub const HISTORY: usize = 10_000;

/// What the emulator has said since the window last looked.
pub struct Inbox {
    events: Mutex<Vec<Event>>,
    /// Whether a wake is on its way to the UI thread already, so a flood of
    /// output (`cat` of a large file) is one redraw a frame, not one a read.
    pending: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Inbox {
    fn new(wake: impl Fn() + Send + Sync + 'static) -> Inbox {
        Inbox { events: Mutex::new(Vec::new()), pending: AtomicBool::new(false), wake: Box::new(wake) }
    }

    /// Takes what's waiting and lets the next event wake the UI again.
    pub fn take(&self) -> Vec<Event> {
        self.pending.store(false, Ordering::SeqCst);
        std::mem::take(&mut *self.events.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The emulator's side of the inbox, called from the PTY thread.
#[derive(Clone)]
pub struct Listener(Arc<Inbox>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            // A redraw is all these ask, and every wake redraws.
            Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => {}
            other => self.0.events.lock().unwrap_or_else(PoisonError::into_inner).push(other),
        }
        if !self.0.pending.swap(true, Ordering::SeqCst) {
            (self.0.wake)();
        }
    }
}

/// The grid's size in cells and a cell's in pixels, as the emulator and the
/// PTY take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub columns: usize,
    pub lines: usize,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl Size {
    fn window(self) -> WindowSize {
        let clamp = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        WindowSize {
            num_lines: clamp(self.lines),
            num_cols: clamp(self.columns),
            cell_width: self.cell_width,
            cell_height: self.cell_height,
        }
    }
}

/// A running shell.
pub struct Session {
    pub term: Arc<FairMutex<Term<Listener>>>,
    pub inbox: Arc<Inbox>,
    notifier: Notifier,
    size: Size,
}

impl Session {
    /// Starts `shell` (the person's own, from `$SHELL` or the password
    /// database, when `None`) on a new PTY of `size`. `wake` is called from
    /// the PTY's thread when there's something to draw or read.
    pub fn spawn(
        size: Size,
        shell: Option<(String, Vec<String>)>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Session> {
        let inbox = Arc::new(Inbox::new(wake));
        let listener = Listener(Arc::clone(&inbox));
        let config = Config { scrolling_history: HISTORY, ..Config::default() };
        let term = Term::new(config, &TermSize::new(size.columns, size.lines), listener.clone());
        let term = Arc::new(FairMutex::new(term));
        // xterm-256color is in every Debian (ncurses-base), alacritty's own
        // terminfo only with ncurses-term; the emulator speaks xterm's codes.
        let env = HashMap::from([
            ("TERM".to_owned(), "xterm-256color".to_owned()),
            ("COLORTERM".to_owned(), "truecolor".to_owned()),
        ]);
        let options = Options {
            shell: shell.map(|(program, args)| Shell::new(program, args)),
            working_directory: None,
            drain_on_exit: false,
            env,
        };
        let pty = tty::new(&options, size.window(), 0)?;
        let event_loop = EventLoop::new(Arc::clone(&term), listener, pty, false, false)?;
        let notifier = Notifier(event_loop.channel());
        event_loop.spawn();
        Ok(Session { term, inbox, notifier, size })
    }

    /// Bytes for the shell, as typed.
    pub fn write(&self, bytes: Vec<u8>) {
        self.notifier.notify(bytes);
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// A new grid size: the emulator reflows, the PTY tells the program
    /// (SIGWINCH). Nothing happens if it's the size it was.
    pub fn resize(&mut self, size: Size) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.term.lock().resize(TermSize::new(size.columns, size.lines));
        self.notifier.on_resize(size.window());
    }

    /// The size the emulator says it is, for its replies.
    pub fn window_size(&self) -> WindowSize {
        self.size.window()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // The PTY's thread ends, and the PTY with it (the shell gets SIGHUP).
        let _ = self.notifier.0.send(Msg::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::index::{Column, Line};

    use super::*;

    const SIZE: Size = Size { columns: 40, lines: 6, cell_width: 8, cell_height: 16 };

    fn line_text(term: &Term<Listener>, line: i32) -> String {
        let row = &term.grid()[Line(line)];
        (0..term.columns()).map(|c| row[Column(c)].c).collect::<String>().trim_end().to_owned()
    }

    /// Waits up to 10 s for the screen to satisfy `done`, waking on the
    /// emulator's events.
    fn until(session: &Session, woken: &mpsc::Receiver<()>, done: impl Fn(&Term<Listener>) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            session.inbox.take();
            if done(&session.term.lock()) {
                return true;
            }
            let _ = woken.recv_timeout(Duration::from_millis(50));
        }
        false
    }

    fn sh(script: &str) -> Option<(String, Vec<String>)> {
        Some(("/bin/sh".to_owned(), vec!["-c".to_owned(), script.to_owned()]))
    }

    /// A program's output comes back through the PTY and the emulator onto
    /// the grid, colours and all, and its exit is said.
    #[test]
    fn a_command_runs_and_its_output_is_on_the_grid() {
        let (tx, woken) = mpsc::channel();
        let tx = Mutex::new(tx);
        let wake = move || {
            let _ = tx.lock().map(|tx| tx.send(()));
        };
        let session =
            Session::spawn(SIZE, sh("printf 'hello \\033[31mpty\\033[0m\\n'; echo $TERM $COLORTERM; sleep 0.3"), wake)
                .expect("a pty");
        assert!(
            until(&session, &woken, |term| line_text(term, 0) == "hello pty"
                && line_text(term, 1) == "xterm-256color truecolor"),
            "the output, got {:?}",
            line_text(&session.term.lock(), 0)
        );
        let red = session.term.lock().grid()[Line(0)][Column(6)].fg;
        assert_eq!(red, alacritty_terminal::vte::ansi::Color::Named(alacritty_terminal::vte::ansi::NamedColor::Red));
        let end = Instant::now() + Duration::from_secs(10);
        let mut exited = false;
        while !exited && Instant::now() < end {
            exited = session.inbox.take().iter().any(|e| matches!(e, Event::ChildExit(_) | Event::Exit));
            let _ = woken.recv_timeout(Duration::from_millis(50));
        }
        assert!(exited, "the shell's end is said");
    }

    /// What's typed reaches the program, and a new size reaches it too.
    #[test]
    fn input_and_a_new_size_reach_the_program() {
        let (tx, woken) = mpsc::channel();
        let tx = Mutex::new(tx);
        let wake = move || {
            let _ = tx.lock().map(|tx| tx.send(()));
        };
        let mut session =
            Session::spawn(SIZE, sh("read line; echo \"got $line\"; read again; stty size; sleep 1"), wake)
                .expect("a pty");
        session.write(b"typed\r".to_vec());
        assert!(until(&session, &woken, |term| (0..6).any(|l| line_text(term, l) == "got typed")), "the echo");
        session.resize(Size { columns: 50, lines: 8, ..SIZE });
        assert_eq!(session.term.lock().columns(), 50);
        session.write(b"\r".to_vec());
        assert!(until(&session, &woken, |term| (0..8).any(|l| line_text(term, l) == "8 50")), "stty sees 8 × 50");
    }
}
