//! `zyme-session --shell`: keeps `zyme-shell --panels` running for the
//! session ([197]). Wayfire's autostart starts this once; it starts the
//! shell and, if the shell crashes, starts it again a moment later. The
//! windows belong to Wayfire, so they're untouched, and a new shell finds
//! them again through the compositor (the taskbar's list, the workspaces).
//!
//! *Why a loop here rather than a systemd user unit:* the session isn't a
//! systemd one. It's started from the tty1 login (`zyme-session.sh`) and
//! becomes Wayfire, and the shell needs what Wayfire's autostart hands its
//! programs (`WAYLAND_DISPLAY`, `WAYFIRE_SOCKET`, `ZYME_SESSION_LOG`). A
//! child of the autostart inherits all of it, and its output goes to the
//! session's log as the shell's did; a unit would need the environment
//! imported into the user manager and its own way to end with the session.
//!
//! What counts as a crash follows systemd's `Restart=on-failure`: anything
//! but a clean exit. A clean exit is code 0 or one of the signals that
//! mean "stop" (`SIGHUP`, `SIGINT`, `SIGTERM`, `SIGPIPE`), which is how
//! the shell goes at Power off, Restart and the end of the session. A shell
//! that keeps crashing is given up on: [`LIMIT`] crashes within [`WINDOW`]
//! and the loop ends, saying why in the session's log.

use std::collections::VecDeque;
use std::io;
use std::process::ExitStatus;
use std::time::{Duration, Instant};

/// How long after a crash the shell is started again: soon enough that the
/// bars are back within a couple of seconds, long enough not to spin.
pub const DELAY: Duration = Duration::from_secs(1);

/// Crashes within [`WINDOW`] after which the shell isn't started again.
pub const LIMIT: usize = 5;

/// The span [`LIMIT`] is counted over.
pub const WINDOW: Duration = Duration::from_secs(60);

/// How one run of the shell ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Exit {
    /// Asked to stop, or stopped by itself: not started again.
    Clean,
    /// Anything else, described for the log.
    Crashed(String),
}

/// The signals that mean "stop", as systemd counts them clean. Their
/// numbers are the same on every Linux architecture Zyme builds for.
#[cfg(unix)]
const CLEAN_SIGNALS: [(i32, &str); 4] = [(1, "SIGHUP"), (2, "SIGINT"), (13, "SIGPIPE"), (15, "SIGTERM")];

/// Names for the signals a crash usually is, for the log.
#[cfg(unix)]
const CRASH_SIGNALS: [(i32, &str); 7] =
    [(4, "SIGILL"), (5, "SIGTRAP"), (6, "SIGABRT"), (7, "SIGBUS"), (8, "SIGFPE"), (9, "SIGKILL"), (11, "SIGSEGV")];

/// Reads an exit status as clean or a crash.
pub fn classify(status: ExitStatus) -> Exit {
    if status.success() {
        return Exit::Clean;
    }
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        if CLEAN_SIGNALS.iter().any(|(number, _)| *number == signal) {
            return Exit::Clean;
        }
        let name = CRASH_SIGNALS.iter().find(|(number, _)| *number == signal).map(|(_, name)| *name);
        return Exit::Crashed(match name {
            Some(name) => format!("killed by {name}"),
            None => format!("killed by signal {signal}"),
        });
    }
    Exit::Crashed(match status.code() {
        Some(code) => format!("exited with code {code}"),
        None => "exited abnormally".to_owned(),
    })
}

/// The crashes still inside the window, oldest first.
pub struct Budget {
    limit: usize,
    window: Duration,
    crashes: VecDeque<Instant>,
}

impl Budget {
    pub fn new(limit: usize, window: Duration) -> Self {
        Self { limit, window, crashes: VecDeque::new() }
    }

    /// Counts a crash at `at`; whether the shell may be started again.
    pub fn crashed(&mut self, at: Instant) -> bool {
        while self.crashes.front().is_some_and(|first| at.duration_since(*first) >= self.window) {
            self.crashes.pop_front();
        }
        self.crashes.push_back(at);
        self.crashes.len() < self.limit
    }
}

/// Why the loop ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The shell exited cleanly (Power off, Restart, asked to stop).
    Clean,
    /// The compositor went, so the session is over.
    SessionEnded,
    /// Too many crashes too close together; the last one, described.
    GaveUp(String),
}

/// Runs `start` (which starts the shell and waits for it) until it exits
/// cleanly, the session ends (`alive` is false), or it has crashed `budget`'s
/// limit within its window, waiting `delay` before each restart. A shell
/// that can't be started at all counts as a crash. Each restart is logged.
pub fn run(
    mut start: impl FnMut() -> io::Result<ExitStatus>,
    alive: impl Fn() -> bool,
    delay: Duration,
    mut budget: Budget,
) -> Outcome {
    loop {
        let why = match start() {
            Ok(status) => match classify(status) {
                Exit::Clean => return Outcome::Clean,
                Exit::Crashed(why) => why,
            },
            Err(err) => format!("could not be started: {err}"),
        };
        if !alive() {
            return Outcome::SessionEnded;
        }
        if !budget.crashed(Instant::now()) {
            return Outcome::GaveUp(why);
        }
        eprintln!("zyme-session: zyme-shell {why}; starting it again");
        std::thread::sleep(delay);
        // The session may have ended while the shell was down.
        if !alive() {
            return Outcome::SessionEnded;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::cell::Cell;
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    fn exited(code: i32) -> ExitStatus {
        ExitStatus::from_raw(code << 8)
    }

    fn killed(signal: i32) -> ExitStatus {
        ExitStatus::from_raw(signal)
    }

    #[test]
    fn a_crash_is_anything_but_a_clean_exit() {
        assert_eq!(classify(exited(0)), Exit::Clean);
        assert_eq!(classify(killed(15)), Exit::Clean, "SIGTERM: Power off, the session ending");
        assert_eq!(classify(killed(1)), Exit::Clean, "SIGHUP");
        assert_eq!(classify(killed(11)), Exit::Crashed("killed by SIGSEGV".into()));
        assert_eq!(classify(killed(6)), Exit::Crashed("killed by SIGABRT".into()));
        assert_eq!(classify(killed(10)), Exit::Crashed("killed by signal 10".into()));
        assert_eq!(classify(exited(101)), Exit::Crashed("exited with code 101".into()), "a panic");
    }

    #[test]
    fn the_budget_forgets_crashes_older_than_its_window() {
        let start = Instant::now();
        let mut budget = Budget::new(5, WINDOW);
        for second in 0..4 {
            assert!(budget.crashed(start + Duration::from_secs(second)));
        }
        assert!(!budget.crashed(start + Duration::from_secs(4)), "the fifth within a minute stops it");

        let mut budget = Budget::new(5, WINDOW);
        for crash in 0..10 {
            assert!(budget.crashed(start + Duration::from_secs(20 * crash)), "three a minute never reach five");
        }
    }

    #[test]
    fn a_crashing_shell_is_started_again_until_it_exits_cleanly() {
        let runs = Cell::new(0);
        let outcome = run(
            || {
                runs.set(runs.get() + 1);
                Ok(if runs.get() < 3 { killed(11) } else { exited(0) })
            },
            || true,
            Duration::ZERO,
            Budget::new(LIMIT, WINDOW),
        );
        assert_eq!(outcome, Outcome::Clean);
        assert_eq!(runs.get(), 3);
    }

    #[test]
    fn five_crashes_within_a_minute_stop_the_restarts() {
        let runs = Cell::new(0);
        let outcome = run(
            || {
                runs.set(runs.get() + 1);
                Ok(killed(11))
            },
            || true,
            Duration::ZERO,
            Budget::new(LIMIT, WINDOW),
        );
        assert_eq!(outcome, Outcome::GaveUp("killed by SIGSEGV".into()));
        assert_eq!(runs.get(), LIMIT);
    }

    #[test]
    fn a_clean_exit_or_the_session_ending_is_not_restarted() {
        let runs = Cell::new(0);
        let count = || {
            runs.set(runs.get() + 1);
            Ok(killed(15))
        };
        assert_eq!(run(count, || true, Duration::ZERO, Budget::new(LIMIT, WINDOW)), Outcome::Clean);
        assert_eq!(runs.get(), 1);

        let runs = Cell::new(0);
        let lost = || {
            runs.set(runs.get() + 1);
            Ok(exited(1))
        };
        assert_eq!(run(lost, || false, Duration::ZERO, Budget::new(LIMIT, WINDOW)), Outcome::SessionEnded);
        assert_eq!(runs.get(), 1, "a shell that lost its compositor isn't started again");
    }

    #[test]
    fn a_shell_that_cannot_start_counts_as_a_crash() {
        let outcome =
            run(|| Err(io::Error::from(io::ErrorKind::NotFound)), || true, Duration::ZERO, Budget::new(2, WINDOW));
        assert!(matches!(outcome, Outcome::GaveUp(why) if why.starts_with("could not be started")));
    }
}
