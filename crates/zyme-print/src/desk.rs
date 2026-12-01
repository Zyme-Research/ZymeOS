//! Scan mode with no window: the scanners and the one chosen, its choices,
//! the pass under way and where the last scan went (`apps/print.md` §2,
//! Scan). SANE's answers arrive here from the window's threads
//! ([`Desk::listed`], [`Desk::asked`], [`Desk::done`]); nothing here runs
//! a tool. [`land`] puts a finished scan in its folder under a name no
//! other scan has.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::sane::{self, Offers, Pass, Scanner};

/// What the middle of the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Nothing,
    /// The last preview, at this resolution.
    Preview(Option<u32>),
    /// The last scan kept, where it was written.
    Scan(PathBuf),
}

#[derive(Debug)]
pub struct Desk {
    pub scanners: Vec<Scanner>,
    /// The scanner chosen, by its device name.
    pub scanner: Option<String>,
    /// The scanner last used, from `print.json`: chosen on open when SANE
    /// lists it.
    pub remembered: Option<String>,
    /// The list is being read: the window asks once it's first shown.
    pub listing: bool,
    /// The list has been read at least once.
    pub looked: bool,
    pub list_error: Option<String>,
    /// What the chosen scanner offers, and whether it's being asked.
    pub offers: Offers,
    pub asking: bool,
    known: bool,
    pub resolution: Option<u32>,
    /// Colour rather than grey, where the scanner offers both.
    pub colour: bool,
    /// The feeder rather than the flatbed, where it has both.
    pub feeder: bool,
    /// A pass under way: raised by Cancel, the thread running `scanimage`
    /// watches it.
    pub running: Option<Arc<AtomicBool>>,
    /// Where scans are written: Print's output folder in io.json.
    pub folder: PathBuf,
    pub shown: Shown,
    pub status: String,
}

impl Desk {
    pub fn new(remembered: Option<String>, folder: PathBuf) -> Desk {
        Desk {
            scanners: Vec::new(),
            scanner: None,
            remembered,
            listing: false,
            looked: false,
            list_error: None,
            offers: Offers::default(),
            asking: false,
            known: false,
            resolution: None,
            colour: true,
            feeder: false,
            running: None,
            folder,
            shown: Shown::Nothing,
            status: String::new(),
        }
    }

    pub fn chosen(&self) -> Option<&Scanner> {
        let device = self.scanner.as_deref()?;
        self.scanners.iter().find(|scanner| scanner.device == device)
    }

    /// SANE's list came back. The scanner to ask about, if one is chosen:
    /// the one already chosen if it's still listed, else the one last
    /// used, else the first.
    pub fn listed(&mut self, listed: Result<Vec<Scanner>, String>) -> Option<String> {
        self.listing = false;
        self.looked = true;
        self.scanners = match listed {
            Ok(listed) => {
                self.list_error = None;
                listed
            }
            Err(e) => {
                self.list_error = Some(e);
                Vec::new()
            }
        };
        let has = |device: &Option<String>| {
            device.as_ref().filter(|device| self.scanners.iter().any(|s| &s.device == *device)).cloned()
        };
        let pick = has(&self.scanner)
            .or_else(|| has(&self.remembered))
            .or_else(|| self.scanners.first().map(|scanner| scanner.device.clone()));
        let unchanged = pick == self.scanner && self.known;
        self.scanner = pick;
        if self.scanner.is_none() {
            self.forget_offers();
        }
        let device = self.scanner.clone().filter(|_| !unchanged)?;
        self.forget_offers();
        self.asking = true;
        Some(device)
    }

    /// A scanner chosen from the list: its device, to ask what it offers.
    pub fn choose(&mut self, index: usize) -> Option<String> {
        let device = self.scanners.get(index)?.device.clone();
        if self.scanner.as_ref() == Some(&device) {
            return None;
        }
        self.scanner = Some(device.clone());
        self.forget_offers();
        self.asking = true;
        Some(device)
    }

    fn forget_offers(&mut self) {
        self.offers = Offers::default();
        self.known = false;
        self.resolution = None;
        self.feeder = false;
    }

    /// What `device` offers came back. Ignored if another has been chosen
    /// since.
    pub fn asked(&mut self, device: &str, offers: Result<Offers, String>) {
        if self.scanner.as_deref() != Some(device) {
            return;
        }
        self.asking = false;
        match offers {
            Ok(offers) => {
                self.resolution = offers.chosen_resolution();
                self.offers = offers;
                self.known = true;
            }
            Err(e) => self.status = format!("Couldn't ask the scanner what it offers: {e}"),
        }
    }

    pub fn set_resolution(&mut self, dpi: u32) {
        if self.offers.resolutions.contains(&dpi) {
            self.resolution = Some(dpi);
        }
    }

    /// Whether a scan can start now.
    pub fn can_scan(&self) -> bool {
        self.chosen().is_some() && !self.asking && self.running.is_none()
    }

    /// Preview reads the glass: never the feeder, which would take the
    /// sheet.
    pub fn can_preview(&self) -> bool {
        self.can_scan() && !self.feeding()
    }

    /// The feeder is chosen and offered.
    pub fn feeding(&self) -> bool {
        self.feeder && self.offers.sources.is_some()
    }

    /// A pass for what's chosen, into `file`, and the pass started. `None`
    /// if it can't start now.
    pub fn start(&mut self, preview: bool, file: PathBuf) -> Option<(Pass, Arc<AtomicBool>)> {
        if !(if preview { self.can_preview() } else { self.can_scan() }) {
            return None;
        }
        let device = self.scanner.clone()?;
        let pass = Pass {
            device,
            resolution: if preview { self.offers.preview_resolution() } else { self.resolution },
            mode: self.offers.colour.as_ref().map(|(c, g)| if self.colour { c.clone() } else { g.clone() }),
            source: self.offers.sources.as_ref().map(|(f, a)| if self.feeding() { a.clone() } else { f.clone() }),
            file,
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.running = Some(Arc::clone(&stop));
        self.status = if preview { "Previewing…" } else { "Scanning…" }.to_owned();
        Some((pass, stop))
    }

    /// Cancel: the pass under way told to stop.
    pub fn cancel(&mut self) {
        if let Some(stop) = &self.running {
            stop.store(true, Ordering::Relaxed);
            self.status = "Cancelling…".to_owned();
        }
    }

    /// The pass ended: the scan's file (none for a preview), or why not.
    /// Whether it worked, so the scanner is remembered.
    pub fn done(&mut self, result: Result<Option<PathBuf>, String>) -> bool {
        if self.running.take().is_none() {
            return false;
        }
        match result {
            Ok(Some(file)) => {
                let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                self.status = format!("Done: {name} in {}.", shorter(&self.folder));
                self.shown = Shown::Scan(file);
                true
            }
            Ok(None) => {
                let at = self.offers.preview_resolution();
                self.status = match at {
                    Some(dpi) => format!("Preview at {dpi} dpi. Scan makes the real one."),
                    None => "Preview. Scan makes the real one.".to_owned(),
                };
                self.shown = Shown::Preview(at);
                true
            }
            Err(e) if e == sane::CANCELLED => {
                self.status = sane::CANCELLED.to_owned();
                false
            }
            Err(e) => {
                self.status = format!("Couldn't scan: {e}");
                false
            }
        }
    }

    /// The scan kept last, to send to Print mode.
    pub fn last_scan(&self) -> Option<&Path> {
        match &self.shown {
            Shown::Scan(file) => Some(file),
            _ => None,
        }
    }
}

/// A folder as the window says it: Home as `~`.
pub fn shorter(folder: &Path) -> String {
    match std::env::home_dir().and_then(|home| folder.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

/// Where `scanimage` writes before the scan is kept: hidden in the folder
/// itself, so the rename into place stays on one disk and a folder
/// watcher never sees half a picture.
pub fn part_file(folder: &Path, n: u32) -> PathBuf {
    folder.join(format!(".scan-{}-{n}.png.part", std::process::id()))
}

/// Puts a finished scan in `folder` as `scan-<stamp>.png`, or `-2`, `-3`…
/// where that's taken, so scans never overwrite one another.
pub fn land(part: &Path, folder: &Path, stamp: &str) -> io::Result<PathBuf> {
    let name = zyme_io::unclaimed(&format!("scan-{stamp}"), |name| folder.join(format!("{name}.png")).exists());
    let file = folder.join(format!("{name}.png"));
    std::fs::rename(part, &file)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sane::{offers, scanners, tests as fixtures};

    fn desk() -> Desk {
        Desk::new(None, PathBuf::from("/srv/scans"))
    }

    /// The fixture's scanners listed, the first chosen and asked.
    fn ready() -> Desk {
        let mut desk = desk();
        let ask = desk.listed(Ok(scanners(fixtures::LIST)));
        assert_eq!(ask.as_deref(), Some("airscan:e0:Canon MF743C"));
        assert!(!desk.can_scan(), "not while it's asked");
        desk.asked("airscan:e0:Canon MF743C", Ok(offers(fixtures::ESCL)));
        desk
    }

    #[test]
    fn the_scanner_last_used_is_chosen_and_a_refresh_keeps_it() {
        let mut desk = Desk::new(Some("pixma:04A91912_D1A2B3".to_owned()), PathBuf::new());
        assert_eq!(desk.listed(Ok(scanners(fixtures::LIST))).as_deref(), Some("pixma:04A91912_D1A2B3"));
        let mut desk = ready();
        assert_eq!(desk.listed(Ok(scanners(fixtures::LIST))), None, "nothing asked again");
        assert_eq!(desk.resolution, Some(300));
        let mut desk = Desk::new(Some("gone".to_owned()), PathBuf::new());
        assert_eq!(desk.listed(Ok(scanners(fixtures::LIST))).as_deref(), Some("airscan:e0:Canon MF743C"));
    }

    #[test]
    fn with_no_scanners_nothing_can_scan() {
        let mut desk = desk();
        assert_eq!(desk.listed(Ok(scanners(fixtures::NONE))), None);
        assert!(!desk.can_scan() && !desk.can_preview());
        assert_eq!(desk.start(false, PathBuf::from("x")).map(|(pass, _)| pass), None);
        desk.listed(Err("SANE isn't installed (no scanimage).".to_owned()));
        assert_eq!(desk.list_error.as_deref(), Some("SANE isn't installed (no scanimage)."));
    }

    #[test]
    fn a_scan_takes_the_choices_and_a_preview_the_lowest_resolution_on_the_flatbed() {
        let mut desk = ready();
        desk.colour = false;
        desk.set_resolution(600);
        desk.set_resolution(450);
        assert_eq!(desk.resolution, Some(600), "only a resolution offered");
        let (pass, _) = desk.start(true, PathBuf::from("/tmp/preview.png")).expect("a preview");
        assert_eq!(
            pass,
            Pass {
                device: "airscan:e0:Canon MF743C".to_owned(),
                resolution: Some(75),
                mode: Some("Gray".to_owned()),
                source: Some("Flatbed".to_owned()),
                file: PathBuf::from("/tmp/preview.png"),
            }
        );
        assert_eq!(desk.status, "Previewing…");
        assert!(!desk.can_scan(), "one pass at a time");
        assert!(desk.done(Ok(None)), "a preview uses the scanner too");
        assert_eq!(desk.shown, Shown::Preview(Some(75)));
        assert_eq!(desk.status, "Preview at 75 dpi. Scan makes the real one.");

        desk.feeder = true;
        assert!(!desk.can_preview(), "the feeder would take the sheet");
        let (pass, _) = desk.start(false, PathBuf::from("/srv/scans/.part")).expect("a scan");
        assert_eq!((pass.resolution, pass.source.as_deref()), (Some(600), Some("ADF")));
        assert_eq!(desk.status, "Scanning…");
        assert!(desk.done(Ok(Some(PathBuf::from("/srv/scans/scan-20261201-101500.png")))));
        assert_eq!(desk.status, "Done: scan-20261201-101500.png in /srv/scans.");
        assert_eq!(desk.last_scan(), Some(Path::new("/srv/scans/scan-20261201-101500.png")));
    }

    #[test]
    fn cancel_stops_the_pass_and_a_failure_says_why() {
        let mut desk = ready();
        let (_, stop) = desk.start(false, PathBuf::from("x")).expect("a scan");
        desk.cancel();
        assert!(stop.load(Ordering::Relaxed));
        assert_eq!(desk.status, "Cancelling…");
        assert!(!desk.done(Err(sane::CANCELLED.to_owned())));
        assert_eq!(desk.status, "Cancelled.");
        assert!(desk.can_scan());
        desk.start(false, PathBuf::from("x"));
        desk.done(Err("Document feeder out of documents.".to_owned()));
        assert_eq!(desk.status, "Couldn't scan: Document feeder out of documents.");
        assert_eq!(desk.shown, Shown::Nothing);
    }

    #[test]
    fn a_scanner_without_choices_is_scanned_as_it_is() {
        let mut desk = desk();
        desk.listed(Ok(scanners("device `pixma:1' is a CANON Canon LiDE 300 flatbed scanner\n")));
        desk.asked("pixma:1", Ok(offers("")));
        desk.feeder = true;
        assert!(desk.can_preview(), "no feeder offered, so it's the glass");
        let (pass, _) = desk.start(false, PathBuf::from("x")).expect("a scan");
        assert_eq!((pass.resolution, pass.mode, pass.source), (None, None, None));
    }

    /// A scratch folder under the workspace's `target/`.
    fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/zyme-print-tests").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    #[test]
    fn scans_land_as_pngs_that_never_overwrite_one_another() {
        let folder = scratch("land");
        let mut kept = Vec::new();
        for n in 0..3 {
            let part = part_file(&folder, n);
            assert!(part.file_name().is_some_and(|name| name.to_string_lossy().starts_with(".scan-")));
            std::fs::write(&part, [n as u8]).expect("part");
            kept.push(land(&part, &folder, "20261201-101500").expect("landed"));
            assert!(!part.exists());
        }
        let names: Vec<_> =
            kept.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["scan-20261201-101500.png", "scan-20261201-101500-2.png", "scan-20261201-101500-3.png"]);
        assert_eq!(std::fs::read(&kept[1]).expect("read"), [1]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
