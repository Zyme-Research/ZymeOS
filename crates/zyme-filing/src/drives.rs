//! Drives: the flash drives, hard drives and other disks plugged into the
//! machine, as Files' sidebar lists them, and mounting and ejecting them
//! ([192], #324).
//!
//! This is the thin layer between Zyme and the platform's volumes. On
//! Linux it reads `lsblk --json` (util-linux, always there) for what's
//! plugged in and asks **udisks** to mount, unmount and power off through
//! `udisksctl`, as the rest of Zyme asks NetworkManager and PipeWire
//! through their command-line tools. *A subprocess keeps D-Bus out of the
//! crate, and udisks is what lets the person at the machine mount without
//! root (polkit).* macOS and Windows list nothing yet; their volumes come
//! later, behind the same calls.
//!
//! What's listed is every filesystem Zyme can read and write (FAT32,
//! exFAT, NTFS, ext4 and the usual others) on a disk that isn't the
//! system's: a disk is the system's when anything on it is mounted outside
//! `/media` and `/run/media`, where udisks mounts (the root, `/boot`, swap,
//! the live medium at `/run/live/medium`). EFI system, Microsoft reserved,
//! Windows recovery and BIOS boot partitions are left out, as file managers
//! leave them out. A drive on a removable or hot-plugged disk (USB, an SD
//! card) is [`Drive::removable`]: the session mounts it when it arrives
//! ([`Arrivals`], in `zyme-session --follow`); an internal one waits for a
//! click in Files.
//!
//! [`Watch`] follows them cheaply: it reads `/proc/partitions` and the
//! mount table each tick and runs `lsblk` only when either changed, and
//! for a few seconds after, while udev is still reading a new disk's label
//! and filesystem.

use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::listing::size_label;

/// One filesystem on a disk that isn't the system's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Its block device: `/dev/sdb1`, or `/dev/sdb` for a drive with no
    /// partition table.
    pub device: PathBuf,
    /// The whole disk it's on, the one powered off on eject.
    pub disk: PathBuf,
    /// Its label, or its size when it has none (`16 GB drive`).
    pub name: String,
    /// The filesystem, as `lsblk` names it (`vfat`, `exfat`, `ntfs`, `ext4`).
    pub fs: String,
    /// Where it's mounted, if it is.
    pub mount: Option<PathBuf>,
    /// On a removable or hot-plugged disk: mounted when it arrives, and
    /// powered off on eject.
    pub removable: bool,
}

/// The filesystems offered: what the kernel and udisks read and write (FAT32
/// as `vfat`), and the read-only disc formats a USB stick may carry.
const MOUNTABLE: [&str; 12] =
    ["vfat", "exfat", "ntfs", "ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "hfsplus", "iso9660", "udf"];

/// Partitions no one browses: EFI system, Microsoft reserved, Windows
/// recovery and BIOS boot, as GPT type GUIDs and MBR type bytes.
const HIDDEN_TYPES: [&str; 6] = [
    "c12a7328-f81f-11d2-ba4b-00a0c93ec93b",
    "e3c9e316-0b5c-4db8-817d-f92df00215ae",
    "de94bba4-06d1-4d40-a16a-bfd50179d6ac",
    "21686148-6449-6e6f-744e-656564454649",
    "0xef",
    "0x27",
];

/// Where udisks mounts (`/media/<user>/<label>` on Debian, `/run/media` on
/// some others). A disk with anything mounted elsewhere is the system's.
const DRIVE_MOUNTS: [&str; 2] = ["/media/", "/run/media/"];

impl Drive {
    pub fn mounted(&self) -> bool {
        self.mount.is_some()
    }

    /// Where `path` is on this drive.
    pub fn holds(&self, path: &Path) -> bool {
        self.mount.as_deref().is_some_and(|mount| path.starts_with(mount))
    }
}

/// `lsblk --json --list`'s output, one device per entry.
#[derive(Deserialize)]
struct Listing {
    blockdevices: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    kname: String,
    pkname: Option<String>,
    path: PathBuf,
    #[serde(rename = "type")]
    kind: String,
    fstype: Option<String>,
    label: Option<String>,
    size: Option<Number>,
    #[serde(default)]
    rm: Flag,
    #[serde(default)]
    hotplug: Flag,
    /// util-linux 2.41 gives `[]` for none, older ones `[null]`.
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
    parttype: Option<String>,
}

/// A flag, a JSON boolean since util-linux 2.37 and `"0"`/`"1"` before.
#[derive(Deserialize, Default)]
#[serde(untagged)]
enum Flag {
    Bool(bool),
    Text(String),
    #[default]
    Unset,
}

impl Flag {
    fn on(&self) -> bool {
        match self {
            Flag::Bool(on) => *on,
            Flag::Text(text) => text == "1",
            Flag::Unset => false,
        }
    }
}

/// A size in bytes (`--bytes`), a number, or a string in older versions.
#[derive(Deserialize)]
#[serde(untagged)]
enum Number {
    Int(u64),
    Text(String),
}

impl Number {
    fn bytes(&self) -> Option<u64> {
        match self {
            Number::Int(bytes) => Some(*bytes),
            Number::Text(text) => text.parse().ok(),
        }
    }
}

/// The drives in `lsblk --json --list --bytes -o` [`COLUMNS`]'s output.
pub fn parse(json: &str) -> Vec<Drive> {
    let Ok(listing) = serde_json::from_str::<Listing>(json) else { return Vec::new() };
    let blocks = listing.blockdevices;
    let parent = |block: &Block| block.pkname.as_deref().and_then(|name| blocks.iter().find(|up| up.kname == name));
    // The disk a device is on: up through partitions, LUKS and LVM.
    let disk_of = |block: &Block| {
        let mut at = block;
        for _ in 0..8 {
            match parent(at) {
                Some(up) => at = up,
                None => break,
            }
        }
        at.kname.clone()
    };
    let system: Vec<String> = blocks
        .iter()
        .filter(|block| {
            block.mountpoints.iter().flatten().any(|mount| !DRIVE_MOUNTS.iter().any(|ok| mount.starts_with(ok)))
        })
        .map(&disk_of)
        .collect();
    blocks
        .iter()
        .filter(|block| block.kind == "part" || block.kind == "disk")
        .filter_map(|block| {
            let fs = block.fstype.as_deref().filter(|fs| MOUNTABLE.contains(fs))?;
            let hidden = block.parttype.as_deref().is_some_and(|kind| HIDDEN_TYPES.contains(&kind));
            let disk_name = disk_of(block);
            if hidden || system.contains(&disk_name) {
                return None;
            }
            let disk = blocks.iter().find(|up| up.kname == disk_name)?;
            let name = match block.label.as_deref().map(str::trim) {
                Some(label) if !label.is_empty() => label.to_owned(),
                _ => match block.size.as_ref().and_then(Number::bytes) {
                    Some(bytes) => format!("{} drive", size_label(bytes)),
                    None => "Drive".to_owned(),
                },
            };
            Some(Drive {
                device: block.path.clone(),
                disk: disk.path.clone(),
                name,
                fs: fs.to_owned(),
                mount: block.mountpoints.iter().flatten().next().map(PathBuf::from),
                removable: disk.rm.on() || disk.hotplug.on() || block.rm.on() || block.hotplug.on(),
            })
        })
        .collect()
}

/// The columns [`parse`] reads.
pub const COLUMNS: &str = "KNAME,PKNAME,PATH,TYPE,FSTYPE,LABEL,SIZE,RM,HOTPLUG,MOUNTPOINTS,PARTTYPE";

/// The drives plugged in now. Nothing where they can't be listed (no
/// `lsblk`, macOS and Windows for now).
pub fn list() -> Vec<Drive> {
    #[cfg(target_os = "linux")]
    {
        let output = Command::new("lsblk")
            .args(["--json", "--list", "--bytes", "-o", COLUMNS])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match output {
            Ok(output) if output.status.success() => parse(&String::from_utf8_lossy(&output.stdout)),
            _ => Vec::new(),
        }
    }
    #[cfg(not(target_os = "linux"))]
    Vec::new()
}

/// What udisksctl said on failing, in plain words: `doing` is what was
/// asked (`mount`, `eject`), `name` the drive's.
pub fn plain_error(said: &str, doing: &str, name: &str) -> String {
    let line = said.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or_default();
    if line.contains("Error.NotAuthorized") {
        return format!("not allowed to {doing} {name}");
    }
    if line.contains("Error.DeviceBusy") || line.contains("target is busy") {
        return format!("{name} is in use: close what's open on it, then eject it again");
    }
    // `Error mounting /dev/sdb1: GDBus.Error:org.freedesktop.UDisks2.Error.Failed: <why>`.
    let why = match line.find("GDBus.Error:") {
        Some(at) => line[at..].split_once(": ").map_or(line, |(_, why)| why),
        None => line.split_once(": ").map_or(line, |(_, why)| why),
    };
    if why.is_empty() { format!("can't {doing} {name}") } else { format!("can't {doing} {name}: {why}") }
}

#[cfg(target_os = "linux")]
fn udisksctl(args: &[&str], device: &Path, doing: &str, name: &str) -> Result<(), String> {
    let output = Command::new("udisksctl")
        .args(args)
        .arg("--no-user-interaction")
        .arg("-b")
        .arg(device)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => format!("can't {doing} {name}: udisks isn't installed"),
            _ => format!("can't {doing} {name}: {err}"),
        })?;
    if output.status.success() {
        return Ok(());
    }
    Err(plain_error(&String::from_utf8_lossy(&output.stderr), doing, name))
}

/// Mounts `drive` through udisks, with udisks' own options (the person's
/// uid on FAT, exFAT and NTFS), and says where. A drive of a Unix
/// filesystem whose top folder belongs to root (a freshly made ext4) is
/// given to the person, so it can be written.
pub fn mount(drive: &Drive) -> Result<PathBuf, String> {
    #[cfg(target_os = "linux")]
    {
        let asked = udisksctl(&["mount"], &drive.device, "mount", &drive.name);
        // Already mounted (by the session, a moment before) is mounted.
        let found = list().into_iter().find(|now| now.device == drive.device).and_then(|now| now.mount);
        match (asked, found) {
            (_, Some(mount)) => {
                own_top(&mount, &drive.fs);
                Ok(mount)
            }
            (Err(err), None) => Err(err),
            (Ok(()), None) => Err(format!("{} was mounted but can't be found", drive.name)),
        }
    }
    #[cfg(not(target_os = "linux"))]
    Err(format!("can't mount {}: drives are Linux-only for now", drive.name))
}

/// The filesystems with Unix owners, whose top folder may belong to root.
#[cfg(target_os = "linux")]
const UNIX_FILESYSTEMS: [&str; 6] = ["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs"];

/// The top folder of a Unix filesystem made by root, given to the person
/// (the owner of the home folder) through `sudo -n`, which the one user of
/// Zyme OS has without a password. Anything else is left as it is: a drive
/// from another machine keeps its owners.
#[cfg(target_os = "linux")]
fn own_top(mount: &Path, fs: &str) {
    use std::os::unix::fs::MetadataExt;
    if !UNIX_FILESYSTEMS.contains(&fs) {
        return;
    }
    let home = dirs::home_dir().and_then(|home| std::fs::metadata(home).ok());
    let (Ok(top), Some(home)) = (std::fs::metadata(mount), home) else { return };
    if top.uid() != 0 || home.uid() == 0 {
        return;
    }
    let owner = format!("{}:{}", home.uid(), home.gid());
    let given = Command::new("sudo")
        .args(["-n", "chown", owner.as_str(), "--"])
        .arg(mount)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !given.is_ok_and(|status| status.success()) {
        eprintln!("zyme-filing: {} stays root's; it can be read, not written", mount.display());
    }
}

/// Ejects `drive`: every mounted filesystem on its disk (from `all`, the
/// drives listed now) unmounted, then a removable disk powered off, so it
/// can be pulled. A disk that won't power off (some card readers) is still
/// safe once unmounted, so that isn't an error.
pub fn eject(drive: &Drive, all: &[Drive]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let mut mounted: Vec<&Drive> = all.iter().filter(|other| other.disk == drive.disk && other.mounted()).collect();
        if drive.mounted() && !mounted.iter().any(|other| other.device == drive.device) {
            mounted.push(drive);
        }
        for each in mounted {
            if let Err(err) = udisksctl(&["unmount"], &each.device, "eject", &drive.name) {
                // Unmounted already, a moment before, by someone else.
                if list().iter().any(|now| now.device == each.device && now.mounted()) {
                    return Err(err);
                }
            }
        }
        if drive.removable {
            let _ = udisksctl(&["power-off"], &drive.disk, "eject", &drive.name);
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = all;
        Err(format!("can't eject {}: drives are Linux-only for now", drive.name))
    }
}

/// How long after the disks or mounts change `lsblk` keeps being asked:
/// udev reads a new disk's label and filesystem a moment after the kernel
/// lists it.
const SETTLE: Duration = Duration::from_secs(5);

/// The drives, followed: [`Watch::poll`] once a tick.
#[derive(Default)]
pub struct Watch {
    /// `/proc/partitions` and the mount table, as last read.
    stamp: Option<String>,
    /// Asking `lsblk` until then.
    until: Option<Instant>,
    drives: Vec<Drive>,
}

impl Watch {
    pub fn new() -> Self {
        Watch::default()
    }

    /// The drives as last listed.
    pub fn drives(&self) -> &[Drive] {
        &self.drives
    }

    /// The drives, when they changed since the last poll.
    pub fn poll(&mut self) -> Option<&[Drive]> {
        let stamp = stamp();
        let now = Instant::now();
        if self.stamp.as_ref() != Some(&stamp) {
            self.stamp = Some(stamp);
            self.until = Some(now + SETTLE);
        } else if self.until.is_none_or(|until| now >= until) {
            return None;
        }
        self.update(list())
    }

    /// Listed again now, after a mount or an eject.
    pub fn rescan(&mut self) -> &[Drive] {
        self.stamp = Some(stamp());
        self.until = Some(Instant::now() + SETTLE);
        self.update(list());
        &self.drives
    }

    /// `drives` taken as the list; it, when that's a change.
    pub fn update(&mut self, drives: Vec<Drive>) -> Option<&[Drive]> {
        if drives == self.drives {
            return None;
        }
        self.drives = drives;
        Some(&self.drives)
    }
}

/// What tells the watch to ask `lsblk`: the kernel's disks and the mounts.
fn stamp() -> String {
    #[cfg(target_os = "linux")]
    {
        let read = |path| std::fs::read_to_string(path).unwrap_or_default();
        read("/proc/partitions") + &read("/proc/self/mountinfo")
    }
    #[cfg(not(target_os = "linux"))]
    String::new()
}

/// The session's automounter's memory: the drives it has seen, so only one
/// that arrives is mounted. A drive unmounted by hand and left in stays
/// unmounted until it's plugged in again; one at start (there at boot) has
/// just arrived.
#[derive(Default)]
pub struct Arrivals {
    seen: Vec<(PathBuf, String, String)>,
}

impl Arrivals {
    pub fn new() -> Self {
        Arrivals::default()
    }

    /// Of `drives`, the listing now, the removable ones not mounted that
    /// weren't there last time.
    pub fn arrived(&mut self, drives: &[Drive]) -> Vec<Drive> {
        let key = |drive: &Drive| (drive.device.clone(), drive.fs.clone(), drive.name.clone());
        let new = drives
            .iter()
            .filter(|drive| drive.removable && !drive.mounted() && !self.seen.contains(&key(drive)))
            .cloned()
            .collect();
        self.seen = drives.iter().map(key).collect();
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lsblk --json --list --bytes -o COLUMNS` on a dev machine (util-linux
    /// 2.42; trixie's 2.41 writes the same shape), trimmed: an internal
    /// NVMe with Windows on it (ESP, reserved, Windows, recovery), the
    /// system disk (ESP at /boot, LUKS with btrfs at /), swap on zram, and
    /// two drives as udisks shows them: a FAT32 USB stick mounted at
    /// /media/user/SCANS and an unlabelled exFAT one not mounted yet.
    const RECORDED: &str = r#"{
   "blockdevices": [
      {"kname": "sda", "pkname": null, "path": "/dev/sda", "type": "disk", "fstype": null, "label": null,
       "size": 1000204886016, "rm": false, "hotplug": false, "mountpoints": [], "parttype": null},
      {"kname": "sda1", "pkname": "sda", "path": "/dev/sda1", "type": "part", "fstype": "vfat", "label": null,
       "size": 2147483648, "rm": false, "hotplug": false, "mountpoints": ["/boot"],
       "parttype": "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"},
      {"kname": "sda2", "pkname": "sda", "path": "/dev/sda2", "type": "part", "fstype": "crypto_LUKS",
       "label": null, "size": 998054559744, "rm": false, "hotplug": false, "mountpoints": [],
       "parttype": "4f68bce3-e8cd-4db1-96e7-fbcaf984b709"},
      {"kname": "dm-0", "pkname": "sda2", "path": "/dev/mapper/root", "type": "crypt", "fstype": "btrfs",
       "label": null, "size": 998037782528, "rm": false, "hotplug": false,
       "mountpoints": ["/home", "/"], "parttype": null},
      {"kname": "zram0", "pkname": null, "path": "/dev/zram0", "type": "disk", "fstype": "swap",
       "label": "zram0", "size": 67350036480, "rm": false, "hotplug": false, "mountpoints": ["[SWAP]"],
       "parttype": null},
      {"kname": "nvme0n1", "pkname": null, "path": "/dev/nvme0n1", "type": "disk", "fstype": null,
       "label": null, "size": 4000787030016, "rm": false, "hotplug": false, "mountpoints": [],
       "parttype": null},
      {"kname": "nvme0n1p1", "pkname": "nvme0n1", "path": "/dev/nvme0n1p1", "type": "part", "fstype": "vfat",
       "label": null, "size": 104857600, "rm": false, "hotplug": false, "mountpoints": [],
       "parttype": "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"},
      {"kname": "nvme0n1p3", "pkname": "nvme0n1", "path": "/dev/nvme0n1p3", "type": "part", "fstype": null,
       "label": null, "size": 16781312, "rm": false, "hotplug": false, "mountpoints": [],
       "parttype": "e3c9e316-0b5c-4db8-817d-f92df00215ae"},
      {"kname": "nvme0n1p4", "pkname": "nvme0n1", "path": "/dev/nvme0n1p4", "type": "part", "fstype": "ntfs",
       "label": null, "size": 3999161671680, "rm": false, "hotplug": false, "mountpoints": [],
       "parttype": "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"},
      {"kname": "nvme0n1p5", "pkname": "nvme0n1", "path": "/dev/nvme0n1p5", "type": "part", "fstype": "ntfs",
       "label": null, "size": 972029952, "rm": false, "hotplug": false, "mountpoints": [],
       "parttype": "de94bba4-06d1-4d40-a16a-bfd50179d6ac"},
      {"kname": "sdb", "pkname": null, "path": "/dev/sdb", "type": "disk", "fstype": null, "label": null,
       "size": 16008609792, "rm": true, "hotplug": true, "mountpoints": [], "parttype": null},
      {"kname": "sdb1", "pkname": "sdb", "path": "/dev/sdb1", "type": "part", "fstype": "vfat",
       "label": "SCANS", "size": 16007561216, "rm": true, "hotplug": true,
       "mountpoints": ["/media/user/SCANS"], "parttype": "0x0c"},
      {"kname": "sdc", "pkname": null, "path": "/dev/sdc", "type": "disk", "fstype": "exfat", "label": null,
       "size": 64000000000, "rm": false, "hotplug": true, "mountpoints": [], "parttype": null},
      {"kname": "sr0", "pkname": null, "path": "/dev/sr0", "type": "rom", "fstype": "iso9660",
       "label": "Zyme OS", "size": 1479540736, "rm": true, "hotplug": false,
       "mountpoints": ["/run/live/medium"], "parttype": null}
   ]
}"#;

    #[test]
    fn drives_are_the_filesystems_off_the_system_disk() {
        let drives = parse(RECORDED);
        let names: Vec<&str> = drives.iter().map(|drive| drive.name.as_str()).collect();
        // Windows' own partition is listed; its ESP, reserved and recovery
        // ones aren't; nothing of the system disk, swap or the live CD is.
        assert_eq!(names, ["4.0 TB drive", "SCANS", "64 GB drive"]);

        let windows = &drives[0];
        assert_eq!(
            (windows.device.as_path(), windows.disk.as_path()),
            (Path::new("/dev/nvme0n1p4"), Path::new("/dev/nvme0n1"))
        );
        assert!(!windows.removable && !windows.mounted(), "internal: waits for a click");
        assert_eq!(windows.fs, "ntfs");

        let stick = &drives[1];
        assert!(stick.removable);
        assert_eq!(stick.mount.as_deref(), Some(Path::new("/media/user/SCANS")));
        assert!(stick.holds(Path::new("/media/user/SCANS/pictures/a.png")));
        assert!(!stick.holds(Path::new("/media/user/SCANS 2")));
        assert_eq!(stick.disk, Path::new("/dev/sdb"));

        // A drive with no partition table is its own disk; hot-plugged
        // counts as removable.
        let bare = &drives[2];
        assert_eq!((bare.device.as_path(), bare.disk.as_path()), (Path::new("/dev/sdc"), Path::new("/dev/sdc")));
        assert!(bare.removable && bare.fs == "exfat");
    }

    #[test]
    fn older_lsblk_flags_and_empty_mounts_read_the_same() {
        // util-linux before 2.37 wrote flags and sizes as strings, and
        // 2.37–2.40 wrote `[null]` for no mount point.
        let old = r#"{"blockdevices": [
            {"kname": "sdb", "pkname": null, "path": "/dev/sdb", "type": "disk", "fstype": null,
             "label": null, "size": "8000000000", "rm": "1", "hotplug": "1", "mountpoints": [null],
             "parttype": null},
            {"kname": "sdb1", "pkname": "sdb", "path": "/dev/sdb1", "type": "part", "fstype": "ext4",
             "label": "  ", "size": "8000000000", "rm": "1", "hotplug": "1", "mountpoints": [null],
             "parttype": "0x83"}
        ]}"#;
        let drives = parse(old);
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].name, "8.0 GB drive", "a blank label is no label");
        assert!(drives[0].removable && !drives[0].mounted());
        assert!(parse("not json").is_empty());
    }

    #[test]
    fn a_drive_mounted_outside_media_is_the_systems() {
        // A USB stick the live system booted from, or a disk in fstab: its
        // filesystems are the system's, not drives.
        let json = r#"{"blockdevices": [
            {"kname": "sdb", "pkname": null, "path": "/dev/sdb", "type": "disk", "fstype": "iso9660",
             "label": "Zyme OS", "size": 1479540736, "rm": true, "hotplug": true,
             "mountpoints": ["/run/live/medium"], "parttype": null},
            {"kname": "sdb2", "pkname": "sdb", "path": "/dev/sdb2", "type": "part", "fstype": "vfat",
             "label": "DATA", "size": 5000000, "rm": true, "hotplug": true, "mountpoints": [],
             "parttype": "0x0c"}
        ]}"#;
        assert!(parse(json).is_empty());
    }

    fn drive(device: &str, removable: bool, mount: Option<&str>) -> Drive {
        Drive {
            device: PathBuf::from(device),
            disk: PathBuf::from(device.trim_end_matches(char::is_numeric)),
            name: device.to_owned(),
            fs: "vfat".to_owned(),
            mount: mount.map(PathBuf::from),
            removable,
        }
    }

    #[test]
    fn only_a_removable_drive_that_arrives_is_mounted() {
        let mut arrivals = Arrivals::new();
        // At start (boot): the stick that's in is mounted, the internal disk
        // and the one mounted already aren't.
        let boot = [
            drive("/dev/sdb1", true, None),
            drive("/dev/nvme0n1p4", false, None),
            drive("/dev/sdc1", true, Some("/media/user/c")),
        ];
        assert_eq!(arrivals.arrived(&boot), [boot[0].clone()]);
        // Mounted since: nothing new.
        let mounted = [drive("/dev/sdb1", true, Some("/media/user/b")), boot[1].clone(), boot[2].clone()];
        assert!(arrivals.arrived(&mounted).is_empty());
        // Unmounted by hand and left in: stays unmounted.
        assert!(arrivals.arrived(&boot).is_empty());
        // Pulled out, then plugged in again: mounted again.
        assert!(arrivals.arrived(&boot[1..]).is_empty());
        assert_eq!(arrivals.arrived(&boot), [boot[0].clone()]);
    }

    #[test]
    fn udisks_errors_read_in_plain_words() {
        // udisksctl's own lines (trixie's 2.10.1: "Error mounting %s: %s"),
        // with the D-Bus error udisks returns.
        let busy = "Error unmounting /dev/sdb1: GDBus.Error:org.freedesktop.UDisks2.Error.DeviceBusy: Error unmounting /dev/sdb1: target is busy\n";
        assert_eq!(
            plain_error(busy, "eject", "SCANS"),
            "SCANS is in use: close what's open on it, then eject it again"
        );
        let denied = "Error mounting /dev/nvme0n1p4: GDBus.Error:org.freedesktop.UDisks2.Error.NotAuthorizedCanObtain: Not authorized to perform operation\n";
        assert_eq!(plain_error(denied, "mount", "Windows"), "not allowed to mount Windows");
        let failed = "Error mounting /dev/sdb1: GDBus.Error:org.freedesktop.UDisks2.Error.Failed: Error mounting /dev/sdb1 at /media/user/X: wrong fs type, bad option, bad superblock on /dev/sdb1\n";
        assert_eq!(
            plain_error(failed, "mount", "X"),
            "can't mount X: Error mounting /dev/sdb1 at /media/user/X: wrong fs type, bad option, bad superblock on /dev/sdb1"
        );
        assert_eq!(plain_error("", "eject", "X"), "can't eject X");
    }

    #[test]
    fn a_watch_says_only_what_changed() {
        let mut watch = Watch::new();
        assert!(watch.update(Vec::new()).is_none(), "nothing to nothing");
        let one = vec![drive("/dev/sdb1", true, None)];
        assert_eq!(watch.update(one.clone()), Some(one.as_slice()));
        assert!(watch.update(one.clone()).is_none());
        assert_eq!(watch.drives(), one.as_slice());
    }
}
