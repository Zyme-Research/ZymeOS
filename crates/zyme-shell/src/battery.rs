//! The battery beside the clock ([200]), in the Linux session: read from the
//! kernel's power-supply class (`/sys/class/power_supply`), the Linux-only
//! part of the platform layer, on a thread of its own every [`EVERY`].
//!
//! *sysfs rather than UPower:* the session has no UPower and no D-Bus client
//! in the shell, and the kernel's few small files say all the cell shows. A
//! read is done off the UI thread because an ACPI battery's files ask the
//! embedded controller, which can take tens of milliseconds.
//!
//! Only the system's batteries count: a wireless mouse's or headset's (HID,
//! Bluetooth) carries `scope` `Device` and is left out, and a bay with its
//! battery taken out says `present` 0. A machine with none shows nothing.

use std::fs;
use std::path::Path;
use std::time::Duration;

/// Where the kernel lists power supplies.
pub const ROOT: &str = "/sys/class/power_supply";

/// How often the batteries are read: a charger plugged in shows its mark
/// within this.
pub const EVERY: Duration = Duration::from_secs(5);

/// At this percentage and below the cell turns to the alarm colour.
pub const LOW: u8 = 10;

/// What the cell shows: the level, from 0 to 100, and whether it's charging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub percent: u8,
    pub charging: bool,
}

impl Reading {
    /// Whether the cell is in the alarm colour.
    pub fn low(self) -> bool {
        self.percent <= LOW
    }
}

/// One system battery's files, as far as they're there.
struct Battery {
    capacity: Option<u64>,
    energy: Option<(u64, u64)>,
    charge: Option<(u64, u64)>,
    charging: bool,
}

impl Battery {
    /// Its own level: the kernel's `capacity`, else worked out.
    fn percent(&self) -> Option<f64> {
        let ratio = |(now, full): (u64, u64)| (full > 0).then(|| now as f64 * 100.0 / full as f64);
        self.capacity
            .map(|capacity| capacity as f64)
            .or_else(|| self.energy.and_then(ratio))
            .or_else(|| self.charge.and_then(ratio))
    }
}

fn text(dir: &Path, name: &str) -> Option<String> {
    fs::read_to_string(dir.join(name)).ok().map(|text| text.trim().to_owned())
}

fn number(dir: &Path, name: &str) -> Option<u64> {
    text(dir, name)?.parse().ok()
}

fn pair(dir: &Path, now: &str, full: &str) -> Option<(u64, u64)> {
    Some((number(dir, now)?, number(dir, full)?))
}

/// The power supply in `dir`, if it's a system battery that's there.
fn battery(dir: &Path) -> Option<Battery> {
    if text(dir, "type")? != "Battery" {
        return None;
    }
    if text(dir, "scope").as_deref() == Some("Device") || text(dir, "present").as_deref() == Some("0") {
        return None;
    }
    Some(Battery {
        capacity: number(dir, "capacity"),
        energy: pair(dir, "energy_now", "energy_full"),
        charge: pair(dir, "charge_now", "charge_full"),
        charging: text(dir, "status").as_deref() == Some("Charging"),
    })
}

/// The batteries under `root` read as one: their energy together where each
/// says it (two batteries of different sizes), else the mean of their
/// levels; charging when any is. `None` with no system battery, or none
/// whose level can be read.
pub fn read(root: &Path) -> Option<Reading> {
    let mut entries: Vec<_> = fs::read_dir(root).ok()?.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    let batteries: Vec<Battery> = entries.iter().filter_map(|dir| battery(dir)).collect();
    let charging = batteries.iter().any(|battery| battery.charging);
    let together = if batteries.len() > 1 && batteries.iter().all(|battery| battery.energy.is_some()) {
        let (now, full) = batteries
            .iter()
            .filter_map(|battery| battery.energy)
            .fold((0u64, 0u64), |(now, full), (n, f)| (now.saturating_add(n), full.saturating_add(f)));
        (full > 0).then(|| now as f64 * 100.0 / full as f64)
    } else {
        None
    };
    let percent = together.or_else(|| {
        let levels: Vec<f64> = batteries.iter().filter_map(Battery::percent).collect();
        (!levels.is_empty()).then(|| levels.iter().sum::<f64>() / levels.len() as f64)
    })?;
    // Rounded and kept to 0–100: a worn battery can report over 100.
    let percent = percent.round().clamp(0.0, 100.0) as u8;
    Some(Reading { percent, charging })
}

/// Reads the batteries now and every [`EVERY`] after, on a thread of its
/// own, and hands each reading that differs from the last to `on_change`
/// (the first always).
pub fn watch(on_change: impl Fn(Option<Reading>) + Send + 'static) {
    let spawned = std::thread::Builder::new().name("battery".into()).spawn(move || {
        let root = Path::new(ROOT);
        let mut last = read(root);
        on_change(last);
        loop {
            std::thread::sleep(EVERY);
            let now = read(root);
            if now != last {
                on_change(now);
                last = now;
            }
        }
    });
    if let Err(err) = spawned {
        eprintln!("zyme-shell: no battery reading: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A sample `/sys/class/power_supply` in `fixtures/power_supply/`.
    fn sample(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/power_supply").join(name)
    }

    #[test]
    fn a_machine_with_no_battery_shows_nothing() {
        // The dev machine: its one power supply is a wireless mouse's.
        assert_eq!(read(&sample("desktop")), None);
        assert_eq!(read(&sample("no-such-machine")), None, "no power-supply class at all");
    }

    #[test]
    fn discharging_shows_the_level_and_no_mark() {
        let reading = read(&sample("laptop-discharging")).expect("a battery");
        assert_eq!(reading, Reading { percent: 57, charging: false }, "the mouse's 100% is left out");
        assert!(!reading.low());
    }

    #[test]
    fn charging_carries_the_mark() {
        assert_eq!(read(&sample("laptop-charging")), Some(Reading { percent: 81, charging: true }));
        // Full on the charger isn't charging.
        assert_eq!(read(&sample("laptop-full")), Some(Reading { percent: 100, charging: false }));
    }

    #[test]
    fn ten_percent_and_below_is_low() {
        let reading = read(&sample("laptop-low")).expect("a battery");
        assert_eq!(reading, Reading { percent: 7, charging: false });
        assert!(reading.low());
        assert!(Reading { percent: LOW, charging: false }.low());
        assert!(Reading { percent: LOW, charging: true }.low(), "low whether or not it's charging");
        assert!(!Reading { percent: LOW + 1, charging: false }.low());
    }

    #[test]
    fn two_batteries_read_as_their_energy_together() {
        // 10 of 50 Wh and 20 of 20 Wh: 30 of 70, not the mean of 20% and 100%;
        // the empty bay is left out.
        assert_eq!(read(&sample("two-batteries")), Some(Reading { percent: 43, charging: false }));
    }
}
