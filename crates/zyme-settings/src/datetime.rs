//! The clock through `timedatectl` ([174], Linux only): the time zone,
//! whether network time is on and whether the clock is synchronised, read
//! from `timedatectl show`; the zones `timedatectl list-timezones` offers;
//! and network time and the zone set with `set-ntp` and `set-timezone`.
//!
//! timedatectl asks systemd-timedated over D-Bus, which asks polkit. Debian
//! gives those two changes to an admin with a password only; Settings ships a
//! rule (`50-zyme-datetime.rules`) that lets an active local session in
//! `sudo` make them without one, and runs timedatectl with
//! `--no-ask-password` so a refusal comes back as words rather than a wait.

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// What `timedatectl show` says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clock {
    /// The zone's ID (`Europe/London`); "" when none is set (UTC).
    pub zone: String,
    /// A network time service is installed (`CanNTP`).
    pub can_ntp: bool,
    /// Network time is on (`NTP`).
    pub ntp: bool,
    /// The clock has been set from the network (`NTPSynchronized`).
    pub synced: bool,
}

impl Clock {
    /// Whether the clock is synchronised, in plain words.
    pub fn sync_words(&self) -> &'static str {
        if !self.can_ntp {
            "No network time service is installed."
        } else if !self.ntp {
            "Off"
        } else if self.synced {
            "Synchronised"
        } else {
            "Not synchronised yet"
        }
    }
}

/// Reads `timedatectl show`'s `Key=value` lines; a key missing is "no".
pub fn parse_show(text: &str) -> Clock {
    let mut clock = Clock::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let yes = value.trim() == "yes";
        match key.trim() {
            "Timezone" => value.trim().clone_into(&mut clock.zone),
            "CanNTP" => clock.can_ntp = yes,
            "NTP" => clock.ntp = yes,
            "NTPSynchronized" => clock.synced = yes,
            _ => {}
        }
    }
    clock
}

/// Reads `timedatectl list-timezones`: one zone ID a line.
pub fn parse_zones(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned).collect()
}

/// A zone's city (its last part) in words: `America/Port_of_Spain` is "Port
/// of Spain", `UTC` is "UTC".
pub fn city(zone: &str) -> String {
    zone.rsplit('/').next().unwrap_or(zone).replace('_', " ")
}

/// Whether `zone` matches what's typed: anywhere in its ID (so a city, a
/// region or the ID itself), ignoring case, `_` read as a space. Nothing
/// typed matches every zone.
pub fn matches(zone: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase().replace('_', " ");
    query.is_empty() || zone.to_lowercase().replace('_', " ").contains(&query)
}

/// A change asked of timedated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Network time on or off.
    Ntp(bool),
    /// The zone, by ID.
    Zone(String),
}

/// The `timedatectl` program.
#[derive(Debug, Clone)]
pub struct Timedatectl {
    program: PathBuf,
}

impl Default for Timedatectl {
    fn default() -> Timedatectl {
        Timedatectl { program: PathBuf::from("timedatectl") }
    }
}

impl Timedatectl {
    /// Another program in timedatectl's place (a fake, in the tests).
    #[cfg(test)]
    pub fn at(program: impl Into<PathBuf>) -> Timedatectl {
        Timedatectl { program: program.into() }
    }

    /// Runs timedatectl with `args`: its output, or what went wrong in plain
    /// words.
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new(&self.program)
            .arg("--no-ask-password")
            .args(args)
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null())
            .output()
            .map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => "systemd's timedatectl isn't installed.".to_owned(),
                _ => format!("Couldn't run timedatectl: {err}."),
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let said = if stderr.trim().is_empty() { stdout.as_str() } else { &stderr };
        Err(plain(said))
    }

    pub fn read(&self) -> Result<Clock, String> {
        self.run(&["show"]).map(|text| parse_show(&text))
    }

    pub fn zones(&self) -> Result<Vec<String>, String> {
        self.run(&["list-timezones"]).map(|text| parse_zones(&text))
    }

    pub fn act(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::Ntp(on) => self.run(&["set-ntp", if *on { "true" } else { "false" }]),
            Action::Zone(zone) => self.run(&["set-timezone", zone]),
        }
        .map(drop)
    }
}

/// timedatectl's complaint in plain words. Its lines read `Failed to <do
/// something>: <why>`; the line is matched against a short table (polkit
/// refusing, a zone not installed, no NTP service, timedated or the bus not
/// there, no answer); anything else is the why as it is.
pub fn plain(said: &str) -> String {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let why = if line.starts_with("Failed to") { line.split_once(": ").map_or(line, |(_, why)| why) } else { line };
    let lower = line.to_lowercase();
    let table: &[(&[&str], &str)] = &[
        (
            &["access denied", "interactive authentication required", "not authorized", "permission denied"],
            "This account isn't allowed to change the time (polkit refused).",
        ),
        (&["invalid or not installed time zone"], "That time zone isn't installed."),
        (&["ntp not supported"], "No network time service is installed."),
        (
            &[
                "not been booted with systemd",
                "failed to connect to bus",
                "no such file or directory",
                "not activatable",
            ],
            "The time service isn't running (systemd-timedated can't be reached).",
        ),
        (&["timed out", "no reply"], "The time service didn't answer."),
    ];
    for (needles, words) in table {
        if needles.iter().any(|needle| lower.contains(needle)) {
            return (*words).to_owned();
        }
    }
    if why.is_empty() { "timedatectl failed.".to_owned() } else { why.to_owned() }
}
