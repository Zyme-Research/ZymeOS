//! PipeWire through `wpctl` ([147], Linux only): the output and input
//! devices with the default marked and each one's volume and mute, read
//! from `wpctl status`, and the default, volume and mute set with
//! `wpctl set-default`, `set-volume` and `set-mute`.
//!
//! `wpctl status` is written for people and moves between versions, so it
//! is read defensively: only the `Sinks:` and `Sources:` blocks under the
//! top-level `Audio` heading, each line `[*] <id>. <name> [vol: <v>[ MUTED]]`
//! after the tree's box drawing, anything else skipped. The samples it's
//! tested on are kept in `fixtures/`.

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// One output (a sink) or input (a source).
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// PipeWire's object id, which `wpctl` takes.
    pub id: u32,
    pub name: String,
    /// Marked `*`: where sound goes (or comes from) now.
    pub default: bool,
    /// 1.0 is 100%; PipeWire allows more.
    pub volume: f32,
    pub muted: bool,
}

/// Outputs or inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Output,
    Input,
}

/// The audio devices as `wpctl status` lists them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub outputs: Vec<Device>,
    pub inputs: Vec<Device>,
}

impl Snapshot {
    pub fn devices(&self, side: Side) -> &[Device] {
        match side {
            Side::Output => &self.outputs,
            Side::Input => &self.inputs,
        }
    }

    /// The default device: the one marked, else the first listed.
    pub fn default_device(&self, side: Side) -> Option<&Device> {
        let devices = self.devices(side);
        devices.iter().find(|device| device.default).or_else(|| devices.first())
    }
}

/// Reads `wpctl status`.
pub fn parse_status(text: &str) -> Snapshot {
    let mut snapshot = Snapshot::default();
    let mut in_audio = false;
    let mut block: Option<Side> = None;
    for line in text.lines() {
        // A top-level heading ("Audio", "Video", "Settings", "PipeWire …")
        // starts at the margin.
        if line.chars().next().is_some_and(|c| !c.is_whitespace()) {
            in_audio = line.trim() == "Audio";
            block = None;
            continue;
        }
        if !in_audio {
            continue;
        }
        let body = line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '│' | '├' | '└' | '─'));
        let branch = line.contains('├') || line.contains('└');
        if branch {
            // A block's heading: "Sinks:", "Sources:", "Devices:"…
            block = match body.trim().trim_end_matches(':') {
                "Sinks" => Some(Side::Output),
                "Sources" => Some(Side::Input),
                _ => None,
            };
            continue;
        }
        let Some(side) = block else { continue };
        if let Some(device) = parse_device(body) {
            match side {
                Side::Output => snapshot.outputs.push(device),
                Side::Input => snapshot.inputs.push(device),
            }
        }
    }
    snapshot
}

/// `* 66. M Series Headphone + Monitor Out    [vol: 1.00]`, the `*` and the
/// `MUTED` optional.
fn parse_device(body: &str) -> Option<Device> {
    let body = body.trim();
    let (default, rest) = match body.strip_prefix('*') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, body),
    };
    let (id, rest) = rest.split_once('.')?;
    let id: u32 = id.trim().parse().ok()?;
    let mut name = rest.trim();
    let (mut volume, mut muted) = (1.0, false);
    if let Some(open) = name.rfind('[')
        && name.ends_with(']')
        && let Some(vol) = name[open + 1..name.len() - 1].trim().strip_prefix("vol:")
    {
        let mut words = vol.split_whitespace();
        volume = words.next().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        muted = words.any(|word| word.eq_ignore_ascii_case("MUTED"));
        name = name[..open].trim_end();
    }
    if name.is_empty() {
        return None;
    }
    Some(Device { id, name: name.to_owned(), default, volume, muted })
}

/// A change asked of PipeWire.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Default(u32),
    /// The device's volume, 0.0 to 1.0.
    Volume(u32, f32),
    Mute(u32, bool),
}

/// The `wpctl` program.
#[derive(Debug, Clone)]
pub struct Wpctl {
    program: PathBuf,
}

impl Default for Wpctl {
    fn default() -> Wpctl {
        Wpctl { program: PathBuf::from("wpctl") }
    }
}

impl Wpctl {
    /// Another program in wpctl's place (a fake, in the tests).
    #[cfg(test)]
    pub fn at(program: impl Into<PathBuf>) -> Wpctl {
        Wpctl { program: program.into() }
    }

    /// Runs wpctl with `args`: its output, or what went wrong in plain words.
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let output =
            Command::new(&self.program).args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).output().map_err(
                |err| match err.kind() {
                    io::ErrorKind::NotFound => "PipeWire isn't installed (no wpctl).".to_owned(),
                    _ => format!("Couldn't run wpctl: {err}."),
                },
            )?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let said = if stderr.trim().is_empty() { stdout.as_str() } else { &stderr };
        Err(plain(said))
    }

    pub fn read(&self) -> Result<Snapshot, String> {
        self.run(&["status"]).map(|text| parse_status(&text))
    }

    pub fn act(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::Default(id) => self.run(&["set-default", &id.to_string()]),
            Action::Volume(id, volume) => {
                self.run(&["set-volume", &id.to_string(), &format!("{:.2}", volume.clamp(0.0, 1.0))])
            }
            Action::Mute(id, muted) => self.run(&["set-mute", &id.to_string(), if *muted { "1" } else { "0" }]),
        }
        .map(drop)
    }
}

/// wpctl's complaint in plain words: PipeWire not running is said so;
/// anything else is wpctl's first line.
pub fn plain(said: &str) -> String {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    if line.contains("PipeWire") && line.contains("connect") {
        return "PipeWire isn't running.".to_owned();
    }
    let line = line.strip_prefix("Error:").map_or(line, str::trim);
    if line.is_empty() { "wpctl failed.".to_owned() } else { line.to_owned() }
}
