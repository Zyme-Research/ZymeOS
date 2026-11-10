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
//! **Plugging a drive in never changes anything on it** ([211], #352).
//! Mounting asks udisks and nothing else. A Unix filesystem whose top
//! folder the person can't write (a Linux system's `/`, a data disk from
//! another machine, a freshly made ext4, all root's) is listed and opened,
//! read-only in practice ([`Drive::read_only`]). Only [`make_writable`],
//! which the person asks for, changes an owner, and only the top folder of
//! one that looks freshly made.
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
    /// Mounted, a Unix filesystem (ext4, btrfs…), and its top folder isn't
    /// one the person can write: a disk from another Linux system, or one
    /// freshly made by root. It's opened all the same, read-only in
    /// practice, until [`make_writable`]. Set by [`list`], not [`parse`].
    pub read_only: bool,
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
                read_only: false,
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
        let mut drives = match output {
            Ok(output) if output.status.success() => parse(&String::from_utf8_lossy(&output.stdout)),
            _ => return Vec::new(),
        };
        let person = person();
        for drive in &mut drives {
            drive.read_only = locked(drive, person);
        }
        drives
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
/// uid on FAT, exFAT and NTFS), and says where. Nothing on the drive is
/// changed: a Unix filesystem whose top folder the person can't write
/// stays so ([`Drive::read_only`]) until they ask for [`make_writable`].
pub fn mount(drive: &Drive) -> Result<PathBuf, String> {
    #[cfg(target_os = "linux")]
    {
        mount_on(&System, drive)
    }
    #[cfg(not(target_os = "linux"))]
    Err(format!("can't mount {}: drives are Linux-only for now", drive.name))
}

/// Makes a mounted `drive` writable, asked for by the person ("Make
/// writable" in Files): the top folder of a Unix filesystem that looks
/// freshly made ([`fresh`]: nothing in it but `lost+found`) is given to
/// them through `sudo -n chown`, that one folder only. A drive with
/// anything else at its top belongs to another system (a Linux disk's `/`,
/// a data disk from another machine) and is left as it is, said in plain
/// words. A drive they can write already is left too.
pub fn make_writable(drive: &Drive) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        make_writable_on(&System, drive)
    }
    #[cfg(not(target_os = "linux"))]
    Err(format!("can't change {}: drives are Linux-only for now", drive.name))
}

/// The filesystems with Unix owners, whose top folder may not be the
/// person's. FAT, exFAT and NTFS are mounted with their uid by udisks.
#[cfg(target_os = "linux")]
const UNIX_FILESYSTEMS: [&str; 6] = ["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs"];

/// What mounting and making a drive writable ask of the machine, so the
/// tests can stand in for udisks and `sudo`.
#[cfg(target_os = "linux")]
trait Host {
    /// `udisksctl <args> -b <device>`.
    fn udisks(&self, args: &[&str], device: &Path, doing: &str, name: &str) -> Result<(), String>;
    /// The drives plugged in now.
    fn list(&self) -> Vec<Drive>;
    /// The person's uid and gid.
    fn person(&self) -> Option<(u32, u32)>;
    /// `sudo -n chown <owner> -- <path>`, which the one user of Zyme OS
    /// has without a password.
    fn chown(&self, owner: &str, path: &Path) -> Result<(), String>;
}

/// The machine itself.
#[cfg(target_os = "linux")]
struct System;

#[cfg(target_os = "linux")]
impl Host for System {
    fn udisks(&self, args: &[&str], device: &Path, doing: &str, name: &str) -> Result<(), String> {
        udisksctl(args, device, doing, name)
    }

    fn list(&self) -> Vec<Drive> {
        list()
    }

    fn person(&self) -> Option<(u32, u32)> {
        person()
    }

    fn chown(&self, owner: &str, path: &Path) -> Result<(), String> {
        let output = Command::new("sudo")
            .args(["-n", "chown", owner, "--"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .output()
            .map_err(|err| err.to_string())?;
        if output.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stderr);
        Err(said.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or("not allowed").to_owned())
    }
}

/// The person's uid and gid: the owner of the home folder.
#[cfg(target_os = "linux")]
fn person() -> Option<(u32, u32)> {
    use std::os::unix::fs::MetadataExt;
    let home = std::fs::metadata(dirs::home_dir()?).ok()?;
    Some((home.uid(), home.gid()))
}

/// [`mount`], on `host`: udisks, then the listing for where. It never
/// changes anything on the drive (no `sudo`, no `chown`): the session runs
/// it on every drive that's plugged in.
#[cfg(target_os = "linux")]
fn mount_on(host: &impl Host, drive: &Drive) -> Result<PathBuf, String> {
    let asked = host.udisks(&["mount"], &drive.device, "mount", &drive.name);
    // Already mounted (by the session, a moment before) is mounted.
    let found = host.list().into_iter().find(|now| now.device == drive.device).and_then(|now| now.mount);
    match (asked, found) {
        (_, Some(mount)) => Ok(mount),
        (Err(err), None) => Err(err),
        (Ok(()), None) => Err(format!("{} was mounted but can't be found", drive.name)),
    }
}

/// [`make_writable`], on `host`.
#[cfg(target_os = "linux")]
fn make_writable_on(host: &impl Host, drive: &Drive) -> Result<(), String> {
    let name = &drive.name;
    let Some(mount) = drive.mount.as_deref() else { return Err(format!("{name} isn't mounted")) };
    if !UNIX_FILESYSTEMS.contains(&drive.fs.as_str()) {
        return Ok(());
    }
    let person = host.person().ok_or_else(|| format!("can't make {name} writable: no home folder to say whose"))?;
    if top_writable(mount, person) {
        return Ok(());
    }
    if !fresh(mount) {
        return Err(format!("{name} belongs to another system: it has files of its own, so it's left as it is"));
    }
    let owner = format!("{}:{}", person.0, person.1);
    host.chown(&owner, mount).map_err(|why| format!("can't make {name} writable: {why}"))
}

/// Whether the person (`uid`, `gid`) can write the folder at `top`, by its
/// owner and mode bits: what the kernel checks, short of the person's other
/// groups and ACLs. One that can't be read is taken as writable, so it's
/// never flagged on a guess.
#[cfg(target_os = "linux")]
fn top_writable(top: &Path, (uid, gid): (u32, u32)) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::metadata(top) else { return true };
    let mode = meta.mode();
    (meta.uid() == uid && mode & 0o200 != 0) || (meta.gid() == gid && mode & 0o020 != 0) || mode & 0o002 != 0
}

/// A filesystem that looks freshly made: nothing at its top but
/// `lost+found` (ext2/3/4's `mkfs` makes it; btrfs, xfs and f2fs make
/// nothing). One whose top folder can't be read isn't.
#[cfg(target_os = "linux")]
fn fresh(top: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(top) else { return false };
    entries.into_iter().all(|entry| entry.is_ok_and(|entry| entry.file_name() == "lost+found"))
}

/// Whether a mounted Unix filesystem's top folder is one `person` can't
/// write: [`Drive::read_only`].
#[cfg(target_os = "linux")]
fn locked(drive: &Drive, person: Option<(u32, u32)>) -> bool {
    match (drive.mount.as_deref(), person) {
        (Some(mount), Some(person)) => UNIX_FILESYSTEMS.contains(&drive.fs.as_str()) && !top_writable(mount, person),
        _ => false,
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
            read_only: false,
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

    /// A stand-in machine ([211], #352): udisks says yes, the listing has an ext4
    /// drive mounted at `at`, the person is `person`, and every command
    /// asked for is written down instead of run.
    #[cfg(target_os = "linux")]
    struct Fake {
        at: PathBuf,
        person: (u32, u32),
        asked: std::cell::RefCell<Vec<String>>,
    }

    #[cfg(target_os = "linux")]
    impl Fake {
        /// A top folder at a temporary `name` holding `entries`, owned by
        /// this test and `rwxr-xr-x`, as `mkfs` leaves root's; the person
        /// someone else, as root's top folder is to them.
        fn new(name: &str, entries: &[&str]) -> Self {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let at = std::env::temp_dir().join(format!("zyme-drives-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            for entry in entries {
                std::fs::create_dir_all(at.join(entry)).expect("an entry");
            }
            std::fs::create_dir_all(&at).expect("a top folder");
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).expect("its mode");
            let meta = std::fs::metadata(&at).expect("its owner");
            Fake { at, person: (meta.uid() + 1, meta.gid() + 1), asked: Default::default() }
        }

        fn drive(&self, mounted: bool) -> Drive {
            Drive {
                device: PathBuf::from("/dev/sdb1"),
                disk: PathBuf::from("/dev/sdb"),
                name: "DISK".to_owned(),
                fs: "ext4".to_owned(),
                mount: mounted.then(|| self.at.clone()),
                removable: true,
                read_only: false,
            }
        }

        /// The top folder as it is: owner, mode and what's in it.
        fn state(&self) -> (u32, u32, u32, Vec<std::ffi::OsString>) {
            use std::os::unix::fs::MetadataExt;
            let meta = std::fs::metadata(&self.at).expect("the top folder");
            let mut names: Vec<_> = std::fs::read_dir(&self.at)
                .expect("its entries")
                .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
                .collect();
            names.sort();
            (meta.uid(), meta.gid(), meta.mode(), names)
        }

        fn sudo_asked(&self) -> bool {
            self.asked.borrow().iter().any(|line| line.starts_with("sudo"))
        }
    }

    #[cfg(target_os = "linux")]
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.at);
        }
    }

    #[cfg(target_os = "linux")]
    impl Host for Fake {
        fn udisks(&self, args: &[&str], device: &Path, _: &str, _: &str) -> Result<(), String> {
            self.asked.borrow_mut().push(format!("udisksctl {} {}", args.join(" "), device.display()));
            Ok(())
        }

        fn list(&self) -> Vec<Drive> {
            vec![self.drive(true)]
        }

        fn person(&self) -> Option<(u32, u32)> {
            Some(self.person)
        }

        fn chown(&self, owner: &str, path: &Path) -> Result<(), String> {
            self.asked.borrow_mut().push(format!("sudo -n chown {owner} -- {}", path.display()));
            Ok(())
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_drive_from_another_system_is_left_alone_on_mount_and_by_make_writable() {
        // A Linux system's `/` on an external disk: its top folder not the
        // person's, with more than `lost+found` in it.
        let fake = Fake::new("foreign", &["lost+found", "home", "etc"]);
        let before = fake.state();
        assert_eq!(mount_on(&fake, &fake.drive(false)), Ok(fake.at.clone()));
        assert_eq!(*fake.asked.borrow(), ["udisksctl mount /dev/sdb1"], "mounting asks udisks, nothing else");
        assert!(locked(&fake.drive(true), Some(fake.person)), "listed read-only");

        let refused = make_writable_on(&fake, &fake.drive(true));
        assert_eq!(
            refused,
            Err("DISK belongs to another system: it has files of its own, so it's left as it is".into())
        );
        assert!(!fake.sudo_asked());
        assert_eq!(fake.state(), before);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_fresh_drive_is_left_alone_on_mount_and_given_to_the_person_when_asked() {
        // `mkfs.ext4`'s top folder: root's, with `lost+found` alone in it.
        let fake = Fake::new("fresh", &["lost+found"]);
        let before = fake.state();
        assert_eq!(mount_on(&fake, &fake.drive(false)), Ok(fake.at.clone()));
        assert!(!fake.sudo_asked(), "the session's auto-mount never asks sudo");
        assert_eq!(fake.state(), before);
        assert!(locked(&fake.drive(true), Some(fake.person)));

        assert_eq!(make_writable_on(&fake, &fake.drive(true)), Ok(()));
        let owner = format!("{}:{}", fake.person.0, fake.person.1);
        assert_eq!(fake.asked.borrow().last(), Some(&format!("sudo -n chown {owner} -- {}", fake.at.display())));

        // An empty top folder (btrfs, xfs, f2fs make nothing) is fresh too;
        // an unmounted drive has nothing to change.
        let empty = Fake::new("empty", &[]);
        assert_eq!(make_writable_on(&empty, &empty.drive(true)), Ok(()));
        assert!(empty.sudo_asked());
        assert_eq!(make_writable_on(&empty, &empty.drive(false)), Err("DISK isn't mounted".into()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_drive_the_person_can_write_or_owns_by_mount_options_is_never_changed() {
        let mut fake = Fake::new("own", &["pictures"]);
        let (uid, gid, ..) = fake.state();
        fake.person = (uid, gid);
        assert!(!locked(&fake.drive(true), Some(fake.person)));
        assert_eq!(make_writable_on(&fake, &fake.drive(true)), Ok(()));
        // FAT, exFAT and NTFS get the person's uid from udisks.
        let fat = Fake::new("fat", &[]);
        let stick = Drive { fs: "vfat".to_owned(), ..fat.drive(true) };
        assert!(!locked(&stick, Some(fat.person)));
        assert_eq!(make_writable_on(&fat, &stick), Ok(()));
        assert!(!fake.sudo_asked() && !fat.sudo_asked());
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
