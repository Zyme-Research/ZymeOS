//! The session's logs ([551]): the last [`KEPT`] logins', so a crash can be
//! looked into after logging in again.
//!
//! `session.log` is the current login's. Each login moves the older ones
//! along (`session.log.1` is the login before, `session.log.4` the oldest)
//! and starts a new one with a header line. `zyme-session` becomes Wayfire,
//! so it can't see how Wayfire ends: the login hook (`zyme-session.sh`) waits
//! for it and runs `zyme-session --ended STATUS`, which writes the last line.
//! After an abnormal end it also leaves the marker, `session.crashed`, which
//! the next login says on the console and removes.
//!
//! A session with no last line had no chance to write one (a power cut, or a
//! shutdown that stopped the login shell first). The next login notes that in
//! its log, and says nothing: it can't be told from an ordinary Power off.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use crate::supervise::{self, Exit};

/// How many logins' logs are kept, the current one included.
const KEPT: usize = 5;

/// How the last line of a session's log starts.
const ENDED: &str = "zyme-session: session ended";

/// The session's logs and the marker, in one folder.
pub struct Logs {
    dir: PathBuf,
}

impl Logs {
    /// Those in `$XDG_STATE_HOME/zyme` (`~/.local/state/zyme`).
    pub fn open() -> Option<Self> {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".local/state")))?;
        Some(Self { dir: state.join("zyme") })
    }

    /// The log `age` logins ago; 0 is the current one.
    pub fn path(&self, age: usize) -> PathBuf {
        self.dir.join(if age == 0 { "session.log".to_owned() } else { format!("session.log.{age}") })
    }

    fn marker(&self) -> PathBuf {
        self.dir.join("session.crashed")
    }

    /// The current log, for adding to: never emptied, so if the last one
    /// couldn't be moved along it's still there.
    fn append(&self) -> io::Result<File> {
        OpenOptions::new().create(true).append(true).open(self.path(0))
    }

    /// Moves the logs along and starts this login's with `header`.
    pub fn start(&self, header: &str) -> io::Result<File> {
        fs::create_dir_all(&self.dir)?;
        self.note_missing_end()?;
        for age in (0..KEPT - 1).rev() {
            match fs::rename(self.path(age), self.path(age + 1)) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => {
                    eprintln!("zyme-session: can't keep {}: {err}", self.path(age).display());
                }
                _ => {}
            }
        }
        let mut log = self.append()?;
        writeln!(log, "{header}")?;
        Ok(log)
    }

    /// Says so in the last session's log if nothing recorded how it ended.
    fn note_missing_end(&self) -> io::Result<()> {
        let last = match fs::read(self.path(0)) {
            Ok(last) => last,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        if last.split(|byte| *byte == b'\n').any(|line| line.starts_with(ENDED.as_bytes())) {
            return Ok(());
        }
        writeln!(self.append()?, "zyme-session: how this session ended wasn't recorded (a power cut or a shutdown)")
    }

    /// Records how Wayfire ended, from the login shell's `$?`: a line in the
    /// log, and the marker if it was abnormal.
    pub fn end(&self, status: i32) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let (line, why) = match supervise::classify(from_shell(status)) {
            Exit::Clean => (format!("{ENDED} normally"), None),
            Exit::Crashed(why) => {
                let core = if dumps_core(status) { "; its core dump: coredumpctl info wayfire" } else { "" };
                (format!("{ENDED} abnormally: Wayfire {why}{core}"), Some(why))
            }
        };
        writeln!(self.append()?, "{line}")?;
        match why {
            Some(why) => fs::write(self.marker(), why),
            None => Ok(()),
        }
    }

    /// The line for the console if the last session ended abnormally, once.
    /// Asked after [`start`](Self::start), so its log is one login old.
    pub fn crash_notice(&self) -> Option<String> {
        let why = fs::read_to_string(self.marker()).ok()?;
        if let Err(err) = fs::remove_file(self.marker()) {
            eprintln!("zyme-session: can't remove {}: {err}", self.marker().display());
        }
        Some(format!("The last session ended abnormally: Wayfire {why}. Its log: {}", self.path(1).display()))
    }
}

/// The signal in a shell's `$?`, which is 128 and the signal's number for a
/// program a signal ended. Linux's signals end at 64, so 255 is a code.
fn shell_signal(status: i32) -> Option<i32> {
    (129..=192).contains(&status).then(|| status - 128)
}

fn from_shell(status: i32) -> ExitStatus {
    std::os::unix::process::ExitStatusExt::from_raw(shell_signal(status).unwrap_or((status & 0xff) << 8))
}

/// Whether the signal in `$?` leaves a core dump: `SIGQUIT`, `SIGILL`,
/// `SIGTRAP`, `SIGABRT`, `SIGBUS`, `SIGFPE`, `SIGSEGV`, `SIGSYS`.
fn dumps_core(status: i32) -> bool {
    shell_signal(status).is_some_and(|signal| matches!(signal, 3..=8 | 11 | 31))
}

/// The log's first line: when, which ZymeOS (the version of `zyme-desktop`)
/// and which displays. `config` is the Wayfire config being started on.
pub fn header(config: &Path) -> String {
    let time = output(Command::new("date").arg("+%Y-%m-%d %H:%M:%S %z"));
    let version = |package| output(Command::new("dpkg-query").args(["-W", "-f", "${Version}", package]));
    let config = fs::read_to_string(config).unwrap_or_default();
    format!(
        "zyme-session: login {}; ZymeOS {}, zyme-session {}, wayfire {}; displays: {}",
        time.as_deref().unwrap_or("at an unknown time"),
        version("zyme-desktop").as_deref().unwrap_or("(unknown version)"),
        version("zyme-session").as_deref().unwrap_or(env!("CARGO_PKG_VERSION")),
        version("wayfire").as_deref().unwrap_or("(unknown version)"),
        displays(Path::new("/sys/class/drm"), &config),
    )
}

/// What a command prints, if it runs, succeeds and prints anything.
fn output(command: &mut Command) -> Option<String> {
    let output = command.output().ok().filter(|output| output.status.success())?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// The connected displays, as the kernel lists them (`card1-DP-1` is
/// Wayfire's `DP-1`). Wayfire isn't running yet, so the mode and scale are
/// those it's asked for in `config`; with none, the display's preferred mode,
/// and Wayfire's own scale of 1.
fn displays(drm: &Path, config: &str) -> String {
    let mut found: Vec<String> = fs::read_dir(drm)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|connector| {
            let file = connector.file_name();
            let (_, name) = file.to_str()?.strip_prefix("card")?.split_once('-')?;
            let read = |file| fs::read_to_string(connector.path().join(file)).ok();
            if read("status")?.trim() != "connected" {
                return None;
            }
            let mode = output_setting(config, name, "mode").filter(|mode| *mode != "auto").map(str::to_owned);
            if mode.as_deref() == Some("off") {
                return Some(format!("{name} off"));
            }
            let mode = mode
                .or_else(|| read("modes")?.lines().next().map(str::to_owned))
                .unwrap_or_else(|| "unknown mode".to_owned());
            Some(format!("{name} {mode} scale {}", output_setting(config, name, "scale").unwrap_or("1")))
        })
        .collect();
    found.sort();
    if found.is_empty() { "none found".to_owned() } else { found.join(", ") }
}

/// `key` in the config's `[output:NAME]` section.
fn output_setting<'a>(config: &'a str, name: &str, key: &str) -> Option<&'a str> {
    let section = format!("[output:{name}]");
    config
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != section)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .find(|(found, _)| found.trim() == key)
        .map(|(_, value)| value.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Logs in a folder made fresh.
    fn logs(name: &str) -> Logs {
        let dir = std::env::temp_dir().join(format!("zyme-session-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Logs { dir }
    }

    fn read(logs: &Logs, age: usize) -> String {
        fs::read_to_string(logs.path(age)).unwrap_or_default()
    }

    #[test]
    fn the_last_five_logins_are_kept() {
        let logs = logs("kept");
        for login in 1..=7 {
            logs.start(&format!("login {login}")).expect("a log");
            logs.end(0).expect("an end");
        }
        for age in 0..KEPT {
            assert_eq!(read(&logs, age), format!("login {}\n{ENDED} normally\n", 7 - age));
        }
        assert!(!logs.path(KEPT).exists());
        fs::remove_dir_all(&logs.dir).expect("removed");
    }

    #[test]
    fn a_crash_is_recorded_and_said_once() {
        let logs = logs("crash");
        logs.start("one").expect("a log");
        logs.end(139).expect("an end");
        assert_eq!(
            read(&logs, 0),
            format!("one\n{ENDED} abnormally: Wayfire killed by SIGSEGV; its core dump: coredumpctl info wayfire\n")
        );
        logs.start("two").expect("a log");
        let notice = logs.crash_notice().expect("a notice");
        assert!(notice.contains("killed by SIGSEGV") && notice.ends_with("session.log.1"), "{notice}");
        assert_eq!(notice.lines().count(), 1);
        assert_eq!(logs.crash_notice(), None);
        fs::remove_dir_all(&logs.dir).expect("removed");
    }

    #[test]
    fn stopping_is_not_a_crash_and_only_a_core_is_named() {
        let logs = logs("stop");
        logs.start("one").expect("a log");
        for status in [0, 129, 130, 143] {
            logs.end(status).expect("an end");
            assert_eq!(logs.crash_notice(), None, "{status}");
        }
        for (status, why) in [(137, "killed by SIGKILL"), (255, "exited with code 255"), (1, "exited with code 1")] {
            logs.end(status).expect("an end");
            assert!(read(&logs, 0).ends_with(&format!("abnormally: Wayfire {why}\n")), "{status}");
            assert!(logs.crash_notice().is_some());
        }
        fs::remove_dir_all(&logs.dir).expect("removed");
    }

    #[test]
    fn a_session_cut_off_is_noted_in_its_log_alone() {
        let logs = logs("cut");
        logs.start("one").expect("a log");
        logs.start("two").expect("a log");
        assert!(read(&logs, 1).contains("wasn't recorded"));
        assert_eq!(read(&logs, 0), "two\n");
        assert_eq!(logs.crash_notice(), None);
        fs::remove_dir_all(&logs.dir).expect("removed");
    }

    #[test]
    fn the_connected_displays_are_listed_as_configured() {
        let logs = logs("drm");
        for (connector, status, modes) in [
            ("card1-DP-1", "connected\n", "2560x1440\n1920x1080\n"),
            ("card1-HDMI-A-1", "connected\n", "3840x2160\n"),
            ("card1-DP-2", "disconnected\n", ""),
            ("card1-eDP-1", "connected\n", "1920x1080\n"),
        ] {
            let dir = logs.dir.join(connector);
            fs::create_dir_all(&dir).expect("a connector");
            fs::write(dir.join("status"), status).expect("its status");
            fs::write(dir.join("modes"), modes).expect("its modes");
        }
        fs::create_dir_all(logs.dir.join("card1")).expect("the card itself");
        let config = "[core]\nscale = 9\n[output:HDMI-A-1]\nmode = 1920x1080@60000\nscale = 1.5\n\
                      [output:eDP-1]\nmode = off\n[output:DP-1]\nmode = auto\n";
        assert_eq!(
            displays(&logs.dir, config),
            "DP-1 2560x1440 scale 1, HDMI-A-1 1920x1080@60000 scale 1.5, eDP-1 off"
        );
        assert_eq!(displays(&logs.dir.join("missing"), ""), "none found");
        fs::remove_dir_all(&logs.dir).expect("removed");
    }
}
