//! Power off and Restart, from the start menu's Power section (`--panels`,
//! the Linux session, only: the window shape is the contained world and the
//! dev view, where they'd end the host).
//!
//! The start menu asks first; once confirmed, every window gets the usual
//! close request, so an app with unsaved work (Z) can ask to save. When the
//! last window has gone, logind is asked through `systemctl`, which it allows
//! the active local user without a password. If windows are still open after
//! `WAIT` (an app's prompt was cancelled, or an app ignores the request), the
//! shell gives up rather than end what's unsaved.

use std::process::Command;
use std::time::Duration;

/// How long windows have to close before the shell gives up.
pub const WAIT: Duration = Duration::from_secs(60);
/// How often the window list is counted while waiting.
pub const EVERY: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Off,
    Restart,
}

impl Power {
    /// The start menu's ids for the two (`ShellState.power`).
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "poweroff" => Some(Self::Off),
            "reboot" => Some(Self::Restart),
            _ => None,
        }
    }

    /// What `systemctl` is asked to do.
    pub fn verb(self) -> &'static str {
        match self {
            Self::Off => "poweroff",
            Self::Restart => "reboot",
        }
    }

    /// Asks logind, on a thread of its own so the UI never waits on it.
    pub fn run(self) {
        std::thread::spawn(move || match Command::new("systemctl").arg(self.verb()).status() {
            Ok(status) if status.success() => {}
            Ok(status) => eprintln!("zyme-shell: systemctl {} failed ({status})", self.verb()),
            Err(err) => eprintln!("zyme-shell: could not run systemctl {}: {err}", self.verb()),
        });
    }
}

/// Where waiting for the windows stands.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    Act,
    GiveUp,
}

/// With `open` windows left after `waited`: act once none are, give up once
/// `WAIT` has passed with some still open.
pub fn step(open: usize, waited: Duration) -> Step {
    if open == 0 {
        Step::Act
    } else if waited >= WAIT {
        Step::GiveUp
    } else {
        Step::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_ids_ask_logind_for_the_right_thing() {
        assert_eq!(Power::from_id("poweroff").map(Power::verb), Some("poweroff"));
        assert_eq!(Power::from_id("reboot").map(Power::verb), Some("reboot"));
        assert_eq!(Power::from_id("logout"), None, "no Log out");
    }

    #[test]
    fn acts_only_once_every_window_has_closed() {
        assert_eq!(step(2, Duration::ZERO), Step::Wait);
        assert_eq!(step(1, WAIT - EVERY), Step::Wait, "an app may be asking to save");
        assert_eq!(step(0, Duration::from_secs(3)), Step::Act);
        assert_eq!(step(0, WAIT * 2), Step::Act);
        assert_eq!(step(1, WAIT), Step::GiveUp, "never forced over a window that stayed");
    }
}
