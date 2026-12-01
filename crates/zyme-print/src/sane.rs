//! SANE through its command-line tool only (`apps/print.md` §2, Scan):
//! `scanimage -L` for the scanners, `scanimage -d DEVICE -A` for what one
//! offers, and `scanimage -d DEVICE … -o FILE` to scan. *A subprocess, as
//! CUPS is asked through `lpstat` and `lp` ([`crate::cups`]): no libsane
//! binding, and SANE keeps doing what it already does well, `sane-airscan`
//! finding eSCL and WSD scanners on the network and `ipp-usb` putting USB
//! ones there.*
//!
//! Every call goes through [`Run`], so the tests hand the parsers and
//! [`scan_args`] a stand-in and never a real `scanimage`. It's run with
//! `LC_ALL=C`, so the words parsed here are SANE's English ones. A scan
//! can be stopped while it runs: [`Run::run`] is handed a flag, and the
//! real one kills `scanimage` when it's raised.

use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The tool, from `PATH` (`sane-utils`).
pub const PROGRAM: &str = "scanimage";

/// What a stopped scan says.
pub const CANCELLED: &str = "Cancelled.";

/// Runs `scanimage` with `args`: its standard output, or what went wrong
/// in plain words. Raising `stop` ends it early with [`CANCELLED`].
pub trait Run {
    fn run(&self, args: &[String], stop: &AtomicBool) -> Result<String, String>;
}

/// The tool itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

/// How often a running scan looks at its stop flag.
const LOOK: Duration = Duration::from_millis(50);

impl Run for System {
    fn run(&self, args: &[String], stop: &AtomicBool) -> Result<String, String> {
        let mut child = Command::new(PROGRAM)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => "SANE isn't installed (no scanimage).".to_owned(),
                _ => format!("Couldn't run scanimage: {err}."),
            })?;
        // Both pipes drained on threads of their own, so a long answer
        // never fills one and holds the tool.
        let drain = |pipe: Option<Box<dyn Read + Send>>| {
            std::thread::spawn(move || {
                let mut text = Vec::new();
                if let Some(mut pipe) = pipe {
                    let _ = pipe.read_to_end(&mut text);
                }
                String::from_utf8_lossy(&text).into_owned()
            })
        };
        let out = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
        let err = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
        let status = loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CANCELLED.to_owned());
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(LOOK),
                Err(e) => return Err(format!("Couldn't follow scanimage: {e}.")),
            }
        };
        let stdout = out.join().unwrap_or_default();
        let stderr = err.join().unwrap_or_default();
        if status.success() { Ok(stdout) } else { Err(plain(if stderr.trim().is_empty() { &stdout } else { &stderr })) }
    }
}

/// `scanimage`'s error as a sentence: its name and SANE's call names
/// (`sane_start:`) taken off the front.
pub fn plain(said: &str) -> String {
    let line = said.lines().map(str::trim).rev().find(|line| !line.is_empty()).unwrap_or("it failed");
    let mut line = line.strip_prefix("scanimage:").map_or(line, str::trim);
    for call in ["sane_start:", "sane_read:", "sane_open:"] {
        line = line.strip_prefix(call).map_or(line, str::trim);
    }
    let mut line = line.to_owned();
    if let Some(first) = line.get(..1) {
        line = first.to_uppercase() + &line[1..];
    }
    if !line.ends_with('.') {
        line.push('.');
    }
    line
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

/// A scanner SANE can see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanner {
    /// SANE's name for it, what `-d` is given: `airscan:e0:Canon MF743C`.
    pub device: String,
    /// What it says it is: `eSCL Canon MF743C ip=192.168.1.20`.
    pub label: String,
}

impl Scanner {
    /// Its name for the list: an `airscan` device's own (the scanner's
    /// name on the network), else what it says it is.
    pub fn name(&self) -> &str {
        match self.device.strip_prefix("airscan:").and_then(|rest| rest.split_once(':')) {
            Some((_, name)) if !name.is_empty() => name,
            _ => &self.label,
        }
    }

    /// How it's reached, for the list: eSCL or WSD on the network
    /// (`sane-airscan`), else the classic backend's own name.
    pub fn kind(&self) -> String {
        let backend = self.device.split(':').next().unwrap_or_default();
        match (backend, self.device.split(':').nth(1).and_then(|id| id.chars().next())) {
            ("airscan", Some('e')) => "eSCL".to_owned(),
            ("airscan", Some('w')) => "WSD".to_owned(),
            _ => backend.to_owned(),
        }
    }
}

/// The scanners `scanimage -L` lists, one a line:
/// ``device `NAME' is a VENDOR MODEL TYPE``. Its words for none ("No
/// scanners were identified…") list nothing.
pub fn scanners(listed: &str) -> Vec<Scanner> {
    let mut found: Vec<Scanner> = Vec::new();
    for line in listed.lines().map(str::trim) {
        let Some(rest) = line.strip_prefix("device `") else { continue };
        let Some((device, label)) = rest.split_once("' is a ") else { continue };
        if device.is_empty() || found.iter().any(|known| known.device == device) {
            continue;
        }
        found.push(Scanner { device: device.to_owned(), label: label.trim().to_owned() });
    }
    found
}

/// Every scanner SANE can see.
pub fn list(sane: &impl Run) -> Result<Vec<Scanner>, String> {
    sane.run(&args(&["-L"]), &AtomicBool::new(false)).map(|listed| scanners(&listed))
}

/// The resolutions offered where a scanner gives a range
/// (`50..2400dpi`): these stops within it.
const STOPS: [u32; 7] = [75, 100, 150, 200, 300, 600, 1200];

/// The resolution chosen where the scanner has it.
pub const DPI: u32 = 300;

/// The preview's resolution where the scanner offers nothing lower.
pub const PREVIEW_DPI: u32 = 75;

/// What a scanner offers that the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Offers {
    /// Its resolutions in dots per inch, lowest first.
    pub resolutions: Vec<u32>,
    /// The one it starts on, from its own default.
    pub default_resolution: Option<u32>,
    /// Its own words for colour and grey (`--mode`), where it has both.
    pub colour: Option<(String, String)>,
    /// Its own words for the flatbed and the feeder (`--source`), where it
    /// has both.
    pub sources: Option<(String, String)>,
}

/// One option from `-A`: `--name CHOICES [DEFAULT]`, the choices split on
/// `|`. Inactive options are left out.
fn option<'a>(listed: &'a str, name: &str) -> Option<(Vec<&'a str>, Option<&'a str>)> {
    listed.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(name)?.strip_prefix(' ')?;
        let (choices, default) = match rest.rfind(" [") {
            Some(at) => (&rest[..at], rest[at + 2..].strip_suffix(']')),
            None => (rest, None),
        };
        if default == Some("inactive") {
            return None;
        }
        Some((choices.split('|').map(str::trim).filter(|c| !c.is_empty()).collect(), default))
    })
}

/// A resolution's number: `300`, `300dpi`.
fn dpi(word: &str) -> Option<u32> {
    let digits: String = word.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|dpi| *dpi > 0)
}

/// What a scanner offers, from `scanimage -d DEVICE -A`: `--resolution`
/// as a list (`75|150|300|600dpi`) or a range (`50..2400dpi (in steps of
/// 1)`, offered as the usual stops within it), `--mode` and `--source`.
pub fn offers(listed: &str) -> Offers {
    let mut found = Offers::default();
    if let Some((choices, default)) = option(listed, "--resolution") {
        let mut resolutions: Vec<u32> = match choices.as_slice() {
            [range] if range.contains("..") => {
                let range = range.split(" (").next().unwrap_or_default();
                let (low, high) = range.split_once("..").unwrap_or_default();
                match (dpi(low), dpi(high)) {
                    (Some(low), Some(high)) => STOPS.into_iter().filter(|stop| (low..=high).contains(stop)).collect(),
                    _ => Vec::new(),
                }
            }
            choices => choices.iter().filter_map(|choice| dpi(choice)).collect(),
        };
        resolutions.sort_unstable();
        resolutions.dedup();
        found.default_resolution = default.and_then(dpi).filter(|d| resolutions.contains(d));
        found.resolutions = resolutions;
    }
    if let Some((choices, _)) = option(listed, "--mode") {
        let lower = |c: &str| c.to_ascii_lowercase();
        let colour = choices.iter().find(|c| lower(c).contains("color") || lower(c).contains("colour"));
        let grey = choices.iter().find(|c| lower(c).contains("gray") || lower(c).contains("grey"));
        found.colour = colour.zip(grey).map(|(c, g)| ((*c).to_owned(), (*g).to_owned()));
    }
    if let Some((choices, _)) = option(listed, "--source") {
        let lower = |c: &str| c.to_ascii_lowercase();
        let flatbed = choices.iter().find(|c| lower(c).contains("flatbed"));
        // A feeder that scans one side: a duplex choice takes two.
        let feeder = choices.iter().find(|c| {
            let c = lower(c);
            (c.contains("adf") || c.contains("feeder")) && !c.contains("duplex")
        });
        found.sources = flatbed.zip(feeder).map(|(f, a)| ((*f).to_owned(), (*a).to_owned()));
    }
    found
}

impl Offers {
    /// The resolution chosen when the scanner is: 300 where it has it,
    /// else its own default, else its first.
    pub fn chosen_resolution(&self) -> Option<u32> {
        if self.resolutions.contains(&DPI) {
            return Some(DPI);
        }
        self.default_resolution.or_else(|| self.resolutions.first().copied())
    }

    /// The preview's resolution: the lowest offered from 75 up, else the
    /// lowest; [`PREVIEW_DPI`] where none are listed.
    pub fn preview_resolution(&self) -> Option<u32> {
        if self.resolutions.is_empty() {
            return None;
        }
        self.resolutions.iter().copied().find(|dpi| *dpi >= PREVIEW_DPI).or_else(|| self.resolutions.first().copied())
    }
}

/// What a scanner offers, asked of SANE.
pub fn ask(sane: &impl Run, device: &str) -> Result<Offers, String> {
    sane.run(&args(&["-d", device, "-A"]), &AtomicBool::new(false)).map(|listed| offers(&listed))
}

/// One pass, all chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pass {
    pub device: String,
    /// The resolution, where the scanner listed any; else its own.
    pub resolution: Option<u32>,
    /// The scanner's word for the mode, where it offers a choice.
    pub mode: Option<String>,
    /// The scanner's word for the source, where it offers a choice.
    pub source: Option<String>,
    /// Where `scanimage` writes the PNG.
    pub file: PathBuf,
}

/// `scanimage`'s arguments for a pass: `-d DEVICE --format=png
/// [--resolution DPI] [--mode MODE] [--source SOURCE] -o FILE`. One page:
/// no `--batch`, so the feeder takes one sheet.
pub fn scan_args(pass: &Pass) -> Vec<String> {
    let mut list = vec!["-d".to_owned(), pass.device.clone(), "--format=png".to_owned()];
    if let Some(resolution) = pass.resolution {
        list.push("--resolution".to_owned());
        list.push(resolution.to_string());
    }
    if let Some(mode) = &pass.mode {
        list.push("--mode".to_owned());
        list.push(mode.clone());
    }
    if let Some(source) = &pass.source {
        list.push("--source".to_owned());
        list.push(source.clone());
    }
    list.push("-o".to_owned());
    list.push(pass.file.to_string_lossy().into_owned());
    list
}

/// Makes a pass: the PNG is at `pass.file` once it answers `Ok`.
pub fn scan(sane: &impl Run, pass: &Pass, stop: &AtomicBool) -> Result<(), String> {
    sane.run(&scan_args(pass), stop).map(|_| ())
}

#[cfg(test)]
pub mod tests {
    //! The fixtures are written by hand from `scanimage(1)` and the shape
    //! of its `-L` and `-A` output, not captured from a real scanner: the
    //! author's machine is where they get checked (`apps/print.md` §5).

    use std::cell::RefCell;

    use super::*;

    /// A stand-in `scanimage`: the answer for each command line, and every
    /// command line it was asked.
    #[derive(Default)]
    pub struct Fake {
        pub answers: Vec<(String, Result<String, String>)>,
        pub asked: RefCell<Vec<String>>,
    }

    impl Fake {
        pub fn answer(mut self, line: &str, answer: Result<&str, &str>) -> Fake {
            self.answers.push((line.to_owned(), answer.map(str::to_owned).map_err(str::to_owned)));
            self
        }
    }

    impl Run for Fake {
        fn run(&self, args: &[String], stop: &AtomicBool) -> Result<String, String> {
            let line = std::iter::once(PROGRAM.to_owned()).chain(args.iter().cloned()).collect::<Vec<_>>().join(" ");
            self.asked.borrow_mut().push(line.clone());
            if stop.load(Ordering::Relaxed) {
                return Err(CANCELLED.to_owned());
            }
            self.answers
                .iter()
                .find(|(known, _)| *known == line)
                .map_or_else(|| Err("scanimage: not answered".to_owned()), |(_, answer)| answer.clone())
        }
    }

    pub const LIST: &str = "device `airscan:e0:Canon MF743C' is a eSCL Canon MF743C ip=192.168.1.20
device `airscan:w1:Brother DCP-L2550DW' is a WSD Brother DCP-L2550DW ip=192.168.1.31
device `pixma:04A91912_D1A2B3' is a CANON Canon PIXMA MG3600 multi-function peripheral
device `airscan:e0:Canon MF743C' is a eSCL Canon MF743C ip=192.168.1.20
";

    pub const NONE: &str = "
No scanners were identified. If you were expecting something different,
check that the scanner is plugged in, turned on and detected by the
sane-find-scanner tool (if appropriate). Please read the documentation
which came with this software (README, FAQ, manpages).
";

    /// `-A` for a network scanner with a list of resolutions, colour and
    /// grey, and a flatbed and a feeder.
    pub const ESCL: &str = "
All options specific to device `airscan:e0:Canon MF743C':
  Standard:
    --resolution 75|100|150|200|300|600dpi [300]
        Sets the resolution of the scanned image.
    --mode Color|Gray [Color]
        Selects the scan mode (e.g., lineart, monochrome, or color).
    --source Flatbed|ADF|ADF Duplex [Flatbed]
        Selects the scan source (such as a document-feeder).
  Geometry:
    -l 0..215.9mm [0]
        Top-left x position of scan area.
    -t 0..297.011mm [0]
        Top-left y position of scan area.
    -x 0..215.9mm [215.9]
        Width of scan-area.
    -y 0..297.011mm [297.011]
        Height of scan-area.
";

    /// `-A` for a classic backend: a range of resolutions, lineart besides
    /// colour and grey, a flatbed alone, and an inactive option.
    pub const CLASSIC: &str = "
All options specific to device `pixma:04A91912_D1A2B3':
  Scan mode:
    --resolution auto|75|150|300|600|1200|2400dpi [75]
        Sets the resolution of the scanned image.
    --mode auto|Color|Gray|Lineart [Color]
        Selects the scan mode (e.g., lineart, monochrome, or color).
    --source Flatbed [Flatbed]
        Selects the scan source (such as a document-feeder).
    --button-controlled[=(yes|no)] [inactive]
        When enabled, scan process will not start immediately.
";

    #[test]
    fn the_scanners_are_what_scanimage_lists_once_each() {
        let sane = Fake::default().answer("scanimage -L", Ok(LIST));
        let found = list(&sane).expect("listed");
        assert_eq!(
            found.iter().map(|s| (s.device.as_str(), s.kind())).collect::<Vec<_>>(),
            [
                ("airscan:e0:Canon MF743C", "eSCL".to_owned()),
                ("airscan:w1:Brother DCP-L2550DW", "WSD".to_owned()),
                ("pixma:04A91912_D1A2B3", "pixma".to_owned()),
            ]
        );
        assert_eq!(found[0].label, "eSCL Canon MF743C ip=192.168.1.20");
        assert_eq!(found[0].name(), "Canon MF743C");
        assert_eq!(found[2].name(), "CANON Canon PIXMA MG3600 multi-function peripheral");
        assert_eq!(scanners(NONE), []);
    }

    #[test]
    fn scanimages_errors_are_said_plainly() {
        assert_eq!(
            plain("scanimage: sane_start: Document feeder out of documents\n"),
            "Document feeder out of documents."
        );
        assert_eq!(
            plain("scanimage: open of device airscan:e0:X failed: Invalid argument\n"),
            "Open of device airscan:e0:X failed: Invalid argument."
        );
        let sane = Fake::default().answer("scanimage -L", Err("SANE isn't installed (no scanimage)."));
        assert_eq!(list(&sane), Err("SANE isn't installed (no scanimage).".to_owned()));
    }

    #[test]
    fn a_scanners_options_give_its_resolutions_colour_and_sources() {
        let escl = offers(ESCL);
        assert_eq!(escl.resolutions, [75, 100, 150, 200, 300, 600]);
        assert_eq!(escl.chosen_resolution(), Some(300));
        assert_eq!(escl.preview_resolution(), Some(75));
        assert_eq!(escl.colour, Some(("Color".to_owned(), "Gray".to_owned())));
        assert_eq!(escl.sources, Some(("Flatbed".to_owned(), "ADF".to_owned())), "the duplex feeder isn't taken");

        let classic = offers(CLASSIC);
        assert_eq!(classic.resolutions, [75, 150, 300, 600, 1200, 2400]);
        assert_eq!(classic.default_resolution, Some(75));
        assert_eq!(classic.colour, Some(("Color".to_owned(), "Gray".to_owned())));
        assert_eq!(classic.sources, None, "a flatbed alone offers no choice");
    }

    #[test]
    fn a_range_of_resolutions_is_offered_as_stops_and_300_is_chosen_only_where_offered() {
        let range = offers("    --resolution 50..400dpi (in steps of 1) [100]\n    --mode Gray [Gray]\n");
        assert_eq!(range.resolutions, [75, 100, 150, 200, 300]);
        assert_eq!(range.chosen_resolution(), Some(300));
        assert_eq!(range.colour, None, "grey alone offers no choice");
        let small = offers("    --resolution 100|200dpi [200]\n");
        assert_eq!(small.chosen_resolution(), Some(200), "the scanner's own default");
        assert_eq!(small.preview_resolution(), Some(100));
        let bare = offers("");
        assert_eq!((bare.chosen_resolution(), bare.preview_resolution()), (None, None));
    }

    #[test]
    fn scanimage_is_given_the_device_png_and_the_choices_and_one_page() {
        let pass = Pass {
            device: "airscan:e0:Canon MF743C".to_owned(),
            resolution: Some(300),
            mode: Some("Gray".to_owned()),
            source: Some("ADF".to_owned()),
            file: PathBuf::from("/home/user/Print/.scan-20261201-101500.png.part"),
        };
        assert_eq!(
            scan_args(&pass),
            [
                "-d",
                "airscan:e0:Canon MF743C",
                "--format=png",
                "--resolution",
                "300",
                "--mode",
                "Gray",
                "--source",
                "ADF",
                "-o",
                "/home/user/Print/.scan-20261201-101500.png.part",
            ]
        );
        let bare = Pass { resolution: None, mode: None, source: None, ..pass };
        assert_eq!(
            scan_args(&bare),
            ["-d", "airscan:e0:Canon MF743C", "--format=png", "-o", "/home/user/Print/.scan-20261201-101500.png.part"]
        );
    }

    #[test]
    fn a_stopped_scan_is_cancelled() {
        let pass = Pass {
            device: "pixma:1".to_owned(),
            resolution: None,
            mode: None,
            source: None,
            file: PathBuf::from("/tmp/x.png"),
        };
        let line = "scanimage -d pixma:1 --format=png -o /tmp/x.png";
        let sane = Fake::default().answer(line, Ok(""));
        assert_eq!(scan(&sane, &pass, &AtomicBool::new(false)), Ok(()));
        assert_eq!(scan(&sane, &pass, &AtomicBool::new(true)), Err(CANCELLED.to_owned()));
        let jammed = Fake::default().answer(line, Err("Document feeder jammed."));
        assert_eq!(scan(&jammed, &pass, &AtomicBool::new(false)), Err("Document feeder jammed.".to_owned()));
    }
}
