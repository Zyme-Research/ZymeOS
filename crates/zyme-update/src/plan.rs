//! What an update would change, read from apt-get's own output: the
//! simulation (`apt-get -s full-upgrade`, its `Inst` and `Remv` lines) for
//! the packages and their versions, and `--print-uris` for each download's
//! size. apt-get runs with `LC_ALL=C`, so those words are always English.

use std::collections::HashMap;
use std::fmt::Write as _;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// A newer version of an installed package.
    Upgrade,
    /// A package not installed yet, which an upgrade now needs.
    Install,
    /// An installed package the upgrade takes away.
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub package: String,
    pub action: Action,
    /// The version installed now; `None` for an install.
    pub installed: Option<String>,
    /// The version it becomes; `None` for a removal.
    pub new: Option<String>,
    /// Bytes to download for it: 0 when already downloaded, or a removal.
    pub size: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// Bytes to download in all.
    pub download: u64,
}

impl Plan {
    /// The plan from the simulation's and `--print-uris`' outputs.
    pub fn read(simulation: &str, uris: &str) -> Self {
        let sizes = sizes(uris);
        let mut changes = changes(simulation);
        for change in &mut changes {
            if change.action != Action::Remove {
                change.size = sizes.get(base_name(&change.package)).copied().unwrap_or(0);
            }
        }
        Plan { download: sizes.values().sum(), changes }
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// The plan for a person at a terminal: a line a package, then the total.
    pub fn text(&self) -> String {
        if self.is_empty() {
            return "Everything is up to date.\n".to_owned();
        }
        let name_width = self.changes.iter().map(|c| c.package.chars().count()).max().unwrap_or(0);
        let versions: Vec<String> = self.changes.iter().map(versions).collect();
        let version_width = versions.iter().map(|v| v.chars().count()).max().unwrap_or(0);
        let count = self.changes.len();
        let mut text = format!(
            "{count} {} waiting, {} to download:\n",
            if count == 1 { "change" } else { "changes" },
            human_size(self.download)
        );
        for (change, versions) in self.changes.iter().zip(&versions) {
            let size = if change.size > 0 { human_size(change.size) } else { String::new() };
            let line = format!("  {:name_width$}  {versions:version_width$}  {size}", change.package);
            let _ = writeln!(text, "{}", line.trim_end());
        }
        text.push_str("sudo zyme-update apply installs them.\n");
        text
    }
}

fn versions(change: &Change) -> String {
    match (&change.installed, &change.new) {
        (Some(old), Some(new)) => format!("{old} → {new}"),
        (None, Some(new)) => format!("new, {new}"),
        (Some(old), None) => format!("{old}, removed"),
        (None, None) => String::new(),
    }
}

/// A package's name without its `:architecture`, as a `.deb`'s file name has it.
fn base_name(package: &str) -> &str {
    package.split(':').next().unwrap_or(package)
}

/// The `Inst` and `Remv` lines of `apt-get -s`, in its order:
/// `Inst name [installed] (new origin [arch])`, the `[installed]` absent for
/// an install, and `Remv name [installed]`. Every other line is passed over.
pub fn changes(simulation: &str) -> Vec<Change> {
    simulation.lines().filter_map(change).collect()
}

fn change(line: &str) -> Option<Change> {
    let (kind, rest) = line.split_once(' ')?;
    let remove = match kind {
        "Inst" => false,
        "Remv" | "Purg" => true,
        _ => return None,
    };
    let (package, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let rest = rest.trim_start();
    let (installed, rest) = match rest.strip_prefix('[') {
        Some(bracketed) => {
            let (version, rest) = bracketed.split_once(']')?;
            (Some(version.to_owned()), rest.trim_start())
        }
        None => (None, rest),
    };
    let new = if remove {
        None
    } else {
        Some(rest.strip_prefix('(')?.split_whitespace().next()?.trim_end_matches(')').to_owned())
    };
    let action = match (remove, &installed) {
        (true, _) => Action::Remove,
        (false, Some(_)) => Action::Upgrade,
        (false, None) => Action::Install,
    };
    Some(Change { package: package.to_owned(), action, installed, new, size: 0 })
}

/// Each download's size by package name, from `apt-get --print-uris`:
/// `'uri' name_version_arch.deb size hash`.
pub fn sizes(uris: &str) -> HashMap<String, u64> {
    uris.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix('\'')?;
            let (_, rest) = rest.split_once("' ")?;
            let mut fields = rest.split_whitespace();
            let file = fields.next()?;
            let size = fields.next()?.parse().ok()?;
            let name = file.split('_').next()?;
            Some((name.to_owned(), size))
        })
        .collect()
}

/// Bytes as apt says them: decimal units, one place after the point.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from trixie's apt 3.0 in the build container, against a
    /// test repository holding a newer `zhello` (30 November 2026).
    const SIMULATION: &str = "\
Reading package lists...
Building dependency tree...
Reading state information...
Calculating upgrade...
The following packages will be upgraded:
  zhello
1 upgraded, 0 newly installed, 0 to remove and 0 not upgraded.
Inst zhello [1.0] (1.1 localhost [all])
Conf zhello (1.1 localhost [all])
";
    const URIS: &str =
        "'file:/repo/./zhello_1.1_all.deb' zhello_1.1_all.deb 21024 MD5Sum:c4bc2d2c9301a5aed21e4b7700dfa4f6\n";

    /// The shape of a Debian point release: upgrades, a new dependency, a
    /// removal, an epoch, an architecture-qualified name, and a package
    /// that is already downloaded (no URI line).
    const MIXED: &str = "\
NOTE: This is only a simulation!
      apt-get needs root privileges for real execution.
Inst libc6 [2.41-12] (2.41-12+deb13u1 Debian:13.3/stable [amd64]) []
Inst libc-bin [2.41-12] (2.41-12+deb13u1 Debian:13.3/stable [amd64])
Inst libfoo2 (2.0-1 Debian:13.3/stable [amd64])
Remv libfoo1 [1.9-3]
Inst zyme-z [0.30.0~git812.abc1234] (0.31.0-1 Zyme OS:release [amd64])
Inst libbar:i386 [1:1.0-1] (1:1.1-1 Debian:13.3/stable [i386])
Conf libc6 (2.41-12+deb13u1 Debian:13.3/stable [amd64])
Conf libfoo2 (2.0-1 Debian:13.3/stable [amd64])
";
    const MIXED_URIS: &str = "\
'http://deb.debian.org/debian/pool/main/g/glibc/libc6_2.41-12%2bdeb13u1_amd64.deb' libc6_2.41-12+deb13u1_amd64.deb 2843236 SHA256:aa
'http://deb.debian.org/debian/pool/main/f/foo/libfoo2_2.0-1_amd64.deb' libfoo2_2.0-1_amd64.deb 51200 SHA256:bb
'https://stewratt.github.io/ZymeOS/apt/pool/main/zyme-z_0.31.0-1_amd64.deb' zyme-z_0.31.0-1_amd64.deb 9000000 SHA256:cc
'http://deb.debian.org/debian/pool/main/b/bar/libbar_1%3a1.1-1_i386.deb' libbar_1%3a1.1-1_i386.deb 700 SHA256:dd
";

    #[test]
    fn the_recorded_simulation_reads_as_one_upgrade() {
        let plan = Plan::read(SIMULATION, URIS);
        assert_eq!(
            plan.changes,
            [Change {
                package: "zhello".into(),
                action: Action::Upgrade,
                installed: Some("1.0".into()),
                new: Some("1.1".into()),
                size: 21024,
            }]
        );
        assert_eq!(plan.download, 21024);
    }

    #[test]
    fn upgrades_installs_and_removals_are_told_apart() {
        type Seen<'a> = (&'a str, Action, Option<&'a str>, Option<&'a str>, u64);
        let plan = Plan::read(MIXED, MIXED_URIS);
        let seen: Vec<Seen> = plan
            .changes
            .iter()
            .map(|c| (c.package.as_str(), c.action, c.installed.as_deref(), c.new.as_deref(), c.size))
            .collect();
        assert_eq!(
            seen,
            [
                ("libc6", Action::Upgrade, Some("2.41-12"), Some("2.41-12+deb13u1"), 2843236),
                ("libc-bin", Action::Upgrade, Some("2.41-12"), Some("2.41-12+deb13u1"), 0),
                ("libfoo2", Action::Install, None, Some("2.0-1"), 51200),
                ("libfoo1", Action::Remove, Some("1.9-3"), None, 0),
                ("zyme-z", Action::Upgrade, Some("0.30.0~git812.abc1234"), Some("0.31.0-1"), 9000000),
                ("libbar:i386", Action::Upgrade, Some("1:1.0-1"), Some("1:1.1-1"), 700),
            ]
        );
        assert_eq!(plan.download, 2843236 + 51200 + 9000000 + 700);
    }

    #[test]
    fn nothing_to_do_is_an_empty_plan() {
        let simulation = "\
Reading package lists...
Building dependency tree...
Reading state information...
Calculating upgrade...
0 upgraded, 0 newly installed, 0 to remove and 0 not upgraded.
";
        let plan = Plan::read(simulation, "");
        assert!(plan.is_empty());
        assert_eq!(plan.download, 0);
        assert_eq!(plan.text(), "Everything is up to date.\n");
    }

    #[test]
    fn lines_that_are_not_changes_are_passed_over() {
        assert!(changes("Inst\nInstalling\nConf zhello (1.1 localhost [all])\nInst broken [1.0\n").is_empty());
    }

    #[test]
    fn the_text_lines_up_each_package() {
        let text = Plan::read(MIXED, MIXED_URIS).text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "6 changes waiting, 11.9 MB to download:");
        assert_eq!(lines[1], "  libc6        2.41-12 → 2.41-12+deb13u1         2.8 MB");
        assert_eq!(lines[3], "  libfoo2      new, 2.0-1                        51.2 kB");
        assert_eq!(lines[4], "  libfoo1      1.9-3, removed");
        assert_eq!(lines.last(), Some(&"sudo zyme-update apply installs them."));
    }

    #[test]
    fn the_json_names_each_field() {
        let json = serde_json::to_value(Plan::read(SIMULATION, URIS)).expect("serialises");
        assert_eq!(
            json,
            serde_json::json!({
                "changes": [{"package": "zhello", "action": "upgrade", "installed": "1.0", "new": "1.1", "size": 21024}],
                "download": 21024,
            })
        );
    }

    #[test]
    fn sizes_are_said_as_apt_says_them() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(999), "999 B");
        assert_eq!(human_size(21024), "21.0 kB");
        assert_eq!(human_size(2_843_236), "2.8 MB");
        assert_eq!(human_size(1_500_000_000), "1.5 GB");
    }
}
