//! The brightness keys ([200]): `zyme-shell --brightness up|down`, which the
//! session's Wayfire base runs for the panel's brightness keys. It reads the
//! panel's backlight from the kernel's backlight class
//! (`/sys/class/backlight`), the Linux-only part of the platform layer, and
//! asks logind to set the new level.
//!
//! *logind's `SetBrightness` rather than `brightnessctl`:* logind writes the
//! level for the owner of the foreground session on its seat and refuses
//! anyone else (systemd 257's `method_set_brightness`), so it needs no
//! password, no group and no udev rule. Debian's `brightnessctl` writes the
//! file itself, which needs `brightness-udev`'s rule giving the `video`
//! group the backlight (and `input` the LEDs). The call goes out through
//! `busctl`, part of systemd, as the shell runs `systemctl` for Power off.
//!
//! A machine with no backlight (a desktop's monitor) has nothing to step,
//! and the key does nothing.

use std::fs;
use std::path::Path;
use std::process::Command;

/// Where the kernel lists backlights.
pub const ROOT: &str = "/sys/class/backlight";

/// One step of a key press, as a share of the panel's range.
const STEP_PERCENT: u64 = 5;

/// The level a step down stops at, as a share of the range: never fully
/// off, which on many panels is black.
const FLOOR_PERCENT: u64 = 1;

/// A backlight and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlight {
    pub name: String,
    pub brightness: u64,
    pub max: u64,
}

/// Which way a key steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

impl Direction {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            _ => None,
        }
    }
}

/// How sure a backlight's driver is to work, best first, as GNOME's
/// settings daemon orders them: the firmware's (ACPI), the platform's (a
/// laptop maker's driver), then the GPU's raw register.
fn rank(kind: &str) -> u8 {
    match kind {
        "firmware" => 0,
        "platform" => 1,
        "raw" => 2,
        _ => 3,
    }
}

/// The backlight under `root` to step: the best kind, then by name, so the
/// choice is the same each time. `None` when there's none with a range.
pub fn chosen(root: &Path) -> Option<Backlight> {
    let read = |dir: &Path, name: &str| fs::read_to_string(dir.join(name)).ok().map(|text| text.trim().to_owned());
    let mut found: Vec<(u8, Backlight)> = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            let max = read(&dir, "max_brightness")?.parse().ok().filter(|max| *max > 0)?;
            let brightness = read(&dir, "brightness")?.parse().ok()?;
            let kind = read(&dir, "type").unwrap_or_default();
            let name = entry.file_name().into_string().ok()?;
            Some((rank(&kind), Backlight { name, brightness, max }))
        })
        .collect();
    found.sort_by(|(a, one), (b, other)| a.cmp(b).then_with(|| one.name.cmp(&other.name)));
    found.into_iter().next().map(|(_, backlight)| backlight)
}

/// The level after one step from `brightness` of `max`: 5% of the range up
/// or down (at least 1), never above `max` nor, going down, below 1% of the
/// range (at least 1). A level already under that floor isn't raised by a
/// step down.
pub fn stepped(brightness: u64, max: u64, direction: Direction) -> u64 {
    let step = (max * STEP_PERCENT).div_ceil(100).max(1);
    match direction {
        Direction::Up => brightness.saturating_add(step).min(max),
        Direction::Down => {
            let floor = (max * FLOOR_PERCENT).div_ceil(100).max(1);
            if brightness <= floor { brightness } else { brightness.saturating_sub(step).max(floor) }
        }
    }
}

/// Asks logind to set `name`'s level, for this session.
fn set(name: &str, level: u64) -> Result<(), String> {
    let status = Command::new("busctl")
        .args([
            "call",
            "--system",
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
            "SetBrightness",
            "ssu",
            "backlight",
            name,
            &level.to_string(),
        ])
        .status()
        .map_err(|err| format!("could not run busctl: {err}"))?;
    if status.success() { Ok(()) } else { Err(format!("logind would not set {name}'s brightness ({status})")) }
}

/// `zyme-shell --brightness up|down`: one step, on the chosen backlight.
/// Nothing to step (no backlight, already at the end) is no error.
pub fn run(direction: Direction) -> Result<(), String> {
    let Some(backlight) = chosen(Path::new(ROOT)) else { return Ok(()) };
    let level = stepped(backlight.brightness, backlight.max, direction);
    if level == backlight.brightness {
        return Ok(());
    }
    set(&backlight.name, level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A sample `/sys/class/backlight` in `fixtures/backlight/`.
    fn sample(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/backlight").join(name)
    }

    #[test]
    fn the_firmwares_backlight_is_chosen_over_the_gpus() {
        let both = chosen(&sample("both")).expect("a backlight");
        assert_eq!(both, Backlight { name: "acpi_video0".into(), brightness: 60, max: 100 });
        let raw = chosen(&sample("raw")).expect("a backlight");
        assert_eq!(raw, Backlight { name: "amdgpu_bl1".into(), brightness: 128, max: 255 });
        assert_eq!(chosen(&sample("none-here")), None, "a desktop has no backlight");
    }

    #[test]
    fn a_key_steps_five_percent_and_stops_at_the_ends() {
        assert_eq!(stepped(60, 100, Direction::Up), 65);
        assert_eq!(stepped(60, 100, Direction::Down), 55);
        assert_eq!(stepped(98, 100, Direction::Up), 100);
        assert_eq!(stepped(100, 100, Direction::Up), 100);
        // 5% of 96000 is 4800; of 255, 12.75, so 13.
        assert_eq!(stepped(48000, 96000, Direction::Up), 52800);
        assert_eq!(stepped(128, 255, Direction::Down), 115);
    }

    #[test]
    fn a_step_down_never_turns_the_panel_off() {
        assert_eq!(stepped(4, 100, Direction::Down), 1, "down to 1% of the range");
        assert_eq!(stepped(1, 100, Direction::Down), 1);
        assert_eq!(stepped(2000, 96000, Direction::Down), 960);
        assert_eq!(stepped(0, 100, Direction::Down), 0, "a panel already off isn't turned up by Down");
        assert_eq!(stepped(0, 100, Direction::Up), 5);
        assert_eq!(stepped(1, 7, Direction::Down), 1, "a tiny range keeps 1");
    }

    #[test]
    fn the_keys_are_named_up_and_down() {
        assert_eq!(Direction::named("up"), Some(Direction::Up));
        assert_eq!(Direction::named("down"), Some(Direction::Down));
        assert_eq!(Direction::named("sideways"), None);
    }
}
