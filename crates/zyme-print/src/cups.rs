//! CUPS through its command-line tools (`apps/print.md` §2): `lpstat` for
//! the printers and a job's progress, `lpoptions` for what a printer
//! offers, `lp` to print and `cancel` to take a job back. *A subprocess, as
//! Settings asks NetworkManager through `nmcli` and Files asks udisks
//! through `udisksctl`: no libcups binding, no IPP client in the crate, and
//! CUPS keeps doing what it already does well, finding driverless printers
//! on the network and over USB (`ipp-usb`).*
//!
//! Every call goes through [`Run`], so the tests hand the parsers and
//! [`lp_args`] a stand-in and never a real CUPS. The tools are run with
//! `LC_ALL=C`, so the words parsed here are CUPS's English ones.

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Runs one of CUPS's tools: its standard output, or what went wrong in
/// plain words.
pub trait Run {
    fn run(&self, program: &str, args: &[String]) -> Result<String, String>;
}

/// The tools themselves, from `PATH` (`cups-client`).
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

impl Run for System {
    fn run(&self, program: &str, args: &[String]) -> Result<String, String> {
        let output = Command::new(program).args(args).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(
            |err| match err.kind() {
                io::ErrorKind::NotFound => format!("CUPS isn't installed (no {program})."),
                _ => format!("Couldn't run {program}: {err}."),
            },
        )?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            Ok(stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(plain(program, if stderr.trim().is_empty() { &stdout } else { &stderr }))
        }
    }
}

/// A tool's error as a sentence: its own name taken off the front
/// (`lpstat: Scheduler is not running.`), the scheduler's absence said
/// plainly.
pub fn plain(program: &str, said: &str) -> String {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it failed");
    let line = line.strip_prefix(program).and_then(|rest| rest.strip_prefix(':')).map_or(line, str::trim);
    if line.contains("Scheduler is not running") {
        return "The printing service (CUPS) isn't running.".to_owned();
    }
    let mut line = line.to_owned();
    if !line.ends_with('.') {
        line.push('.');
    }
    line
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

/// Whether a printer can take a job now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Idle, waiting for work.
    Ready,
    /// Printing a job, its own or someone else's.
    Printing,
    /// Stopped, with what the printer or CUPS said.
    Stopped(String),
    /// Found on the network or over USB but not set up yet: CUPS sets it up
    /// the first time it's used, so it's ready as far as anyone can tell.
    Found,
}

impl State {
    /// What the printer list says beside its name.
    pub fn words(&self) -> String {
        match self {
            State::Ready => "ready".to_owned(),
            State::Printing => "printing".to_owned(),
            State::Stopped(why) if why.is_empty() => "stopped".to_owned(),
            State::Stopped(why) => format!("stopped: {why}"),
            State::Found => "found, ready".to_owned(),
        }
    }

    pub fn ready(&self) -> bool {
        !matches!(self, State::Stopped(_))
    }
}

/// A printer CUPS can see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printer {
    /// Its queue name, what `lp -d` is given.
    pub name: String,
    pub state: State,
}

/// The destinations `lpstat -e` lists, one a line: the queues set up and
/// the driverless printers CUPS has found by itself.
pub fn destinations(listed: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in listed.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// Each printer's state from `lpstat -p`: `printer NAME is idle.`,
/// `printer NAME now printing JOB.`, `printer NAME disabled since …`, and
/// under a line, indented, the printer's own message (the reason it
/// stopped).
pub fn states(listed: &str) -> Vec<(String, State)> {
    let mut states: Vec<(String, State)> = Vec::new();
    for line in listed.lines() {
        if line.starts_with([' ', '\t']) {
            let message = line.trim();
            if let Some((_, State::Stopped(why))) = states.last_mut()
                && why.is_empty()
            {
                message.clone_into(why);
            }
            continue;
        }
        let Some(rest) = line.strip_prefix("printer ") else { continue };
        let Some((name, said)) = rest.split_once(' ') else { continue };
        let state = if said.starts_with("is idle") {
            State::Ready
        } else if said.starts_with("now printing") {
            State::Printing
        } else if said.starts_with("disabled") {
            State::Stopped(String::new())
        } else {
            continue;
        };
        states.push((name.to_owned(), state));
    }
    states
}

/// CUPS's default printer from `lpstat -d`, if one is set.
pub fn default_destination(said: &str) -> Option<String> {
    said.lines()
        .find_map(|line| line.trim().strip_prefix("system default destination:"))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

/// Every printer CUPS can see, with its state, and its default. With no
/// scheduler, or no CUPS, the error says so.
pub fn printers(cups: &impl Run) -> Result<(Vec<Printer>, Option<String>), String> {
    let names = destinations(&cups.run("lpstat", &args(&["-e"]))?);
    // A failure here leaves every printer Found: `-e` already answered.
    let known = cups.run("lpstat", &args(&["-p"])).map(|listed| states(&listed)).unwrap_or_default();
    let default = cups.run("lpstat", &args(&["-d"])).ok().and_then(|said| default_destination(&said));
    let printers = names
        .into_iter()
        .map(|name| {
            let state = known.iter().find(|(known, _)| *known == name).map_or(State::Found, |(_, state)| state.clone());
            Printer { name, state }
        })
        .collect();
    Ok((printers, default))
}

/// One of a printer's options, as `lpoptions -l` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    /// The option's keyword, what `lp -o` takes: `cupsPrintQuality`.
    pub key: String,
    /// The choices' keywords, in the printer's order.
    pub choices: Vec<String>,
    /// The one marked `*`, the printer's default.
    pub default: Option<String>,
}

impl Choices {
    /// A choice as shown: IPP's `print-quality` numbers named.
    pub fn label(&self, choice: &str) -> String {
        match (self.key.as_str(), choice) {
            ("print-quality", "3") => "Draft".to_owned(),
            ("print-quality", "4") => "Normal".to_owned(),
            ("print-quality", "5") => "High".to_owned(),
            _ => choice.to_owned(),
        }
    }
}

/// `lpoptions -p NAME -l`: one option a line, `Keyword/Label: one *two
/// three`, the default marked `*`.
pub fn options(listed: &str) -> Vec<Choices> {
    listed
        .lines()
        .filter_map(|line| {
            let (head, list) = line.split_once(':')?;
            let key = head.split('/').next()?.trim();
            if key.is_empty() {
                return None;
            }
            let mut default = None;
            let choices = list
                .split_whitespace()
                .map(|choice| match choice.strip_prefix('*') {
                    Some(chosen) => {
                        default = Some(chosen.to_owned());
                        chosen.to_owned()
                    }
                    None => choice.to_owned(),
                })
                .collect();
            Some(Choices { key: key.to_owned(), choices, default })
        })
        .collect()
}

/// The resolution Print renders for when a printer names none.
pub const DPI: f64 = 300.0;

/// Pictures are never rendered finer than this, whatever the printer
/// claims: past it a page only grows.
pub const MOST_DPI: f64 = 600.0;

/// What a printer offers that Print shows.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Capabilities {
    /// Its paper sizes, CUPS's names (`PageSize`).
    pub papers: Vec<String>,
    /// It prints both in colour and in black and white.
    pub colour: bool,
    /// Its quality choices, if it reports any.
    pub quality: Option<Choices>,
    /// The resolution its page is rendered at.
    pub dpi: f64,
}

/// A colour choice's keyword is a grey one: `Gray`, `Grayscale`,
/// `FastGray`, `monochrome`, `KGray`, `Black`…
fn greyish(choice: &str) -> bool {
    let choice = choice.to_ascii_lowercase();
    ["gray", "grey", "mono", "black"].iter().any(|word| choice.contains(word))
}

/// …or a colour one: `RGB`, `CMYK`, `color`, `AdobeRGB`…
fn colourful(choice: &str) -> bool {
    let choice = choice.to_ascii_lowercase();
    ["rgb", "cmy", "color", "colour"].iter().any(|word| choice.contains(word))
}

/// What a printer offers, from its options: the sizes, whether its colour
/// mode (`ColorModel`, or IPP's `print-color-mode`) has both a colour and
/// a grey choice, its quality (`cupsPrintQuality`, or IPP's
/// `print-quality`), and its resolution (`Resolution`, its default, `600dpi`
/// or `600x600dpi`; [`DPI`] if it names none).
pub fn capabilities(listed: &[Choices]) -> Capabilities {
    let find = |keys: &[&str]| listed.iter().find(|option| keys.contains(&option.key.as_str()));
    let papers = find(&["PageSize", "media"]).map(|option| option.choices.clone()).unwrap_or_default();
    let colour = find(&["ColorModel", "print-color-mode"]).is_some_and(|option| {
        option.choices.iter().any(|c| greyish(c)) && option.choices.iter().any(|c| colourful(c) && !greyish(c))
    });
    let quality = find(&["cupsPrintQuality", "print-quality"]).filter(|option| option.choices.len() > 1).cloned();
    let dpi = find(&["Resolution"])
        .and_then(|option| option.default.as_ref().or(option.choices.first()))
        .and_then(|resolution| {
            let digits: String = resolution.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<f64>().ok()
        })
        .filter(|dpi| *dpi >= 72.0)
        .map_or(DPI, |dpi| dpi.min(MOST_DPI));
    Capabilities { papers, colour, quality, dpi }
}

/// What a printer offers, asked of CUPS. A driverless printer not yet set
/// up is set up for this, which may take a few seconds.
pub fn ask(cups: &impl Run, printer: &str) -> Result<Capabilities, String> {
    let listed = cups.run("lpoptions", &args(&["-p", printer, "-l"]))?;
    Ok(capabilities(&options(&listed)))
}

/// A page to print, all chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub printer: String,
    /// The job's name in the queue: the picture's file name.
    pub title: String,
    /// The PDF to print (`crate::pdf`): one page, the paper's size.
    pub file: PathBuf,
    /// CUPS's name for the paper.
    pub paper: String,
    /// Colour (`Some(true)`), black and white (`Some(false)`), or the
    /// printer's own way where it offers no choice (`None`).
    pub colour: Option<bool>,
    pub copies: u32,
    /// The quality option's keyword and the choice, where it has one.
    pub quality: Option<(String, String)>,
}

/// `lp`'s arguments for an order. The page is already the sheet as shown,
/// turned for the paper when it's landscape (`crate::pdf`), so:
/// `print-scaling=none` keeps it at its size (CUPS would otherwise shrink
/// a page as big as the paper into the printable area), the paper is named
/// for the tray, and no orientation is asked for, so nothing turns it
/// twice.
pub fn lp_args(order: &Order) -> Vec<String> {
    let mut list = vec![
        "-d".to_owned(),
        order.printer.clone(),
        "-n".to_owned(),
        order.copies.clamp(1, 99).to_string(),
        "-t".to_owned(),
        order.title.clone(),
        "-o".to_owned(),
        format!("media={}", order.paper),
        "-o".to_owned(),
        "print-scaling=none".to_owned(),
    ];
    if let Some(colour) = order.colour {
        list.push("-o".to_owned());
        list.push(format!("print-color-mode={}", if colour { "color" } else { "monochrome" }));
    }
    if let Some((key, choice)) = &order.quality {
        list.push("-o".to_owned());
        list.push(format!("{key}={choice}"));
    }
    list.push(order.file.to_string_lossy().into_owned());
    list
}

/// The job's id from what `lp` says: `request id is Office-13 (1 file(s))`.
pub fn request_id(said: &str) -> Option<String> {
    said.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("request id is ")?;
        rest.split_whitespace().next().map(str::to_owned)
    })
}

/// Sends an order to CUPS: the job's id.
pub fn submit(cups: &impl Run, order: &Order) -> Result<String, String> {
    let said = cups.run("lp", &lp_args(order))?;
    request_id(&said).ok_or_else(|| "CUPS took the page but gave no job number.".to_owned())
}

/// Where a job is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// Waiting in the queue.
    Queued,
    /// Being printed.
    Printing,
    /// Still queued, the printer stopped, with what it said.
    Held(String),
    /// No longer in the queue: printed, or cancelled.
    Gone,
}

/// A job's place from `lpstat -o PRINTER` (the jobs not yet done, its id
/// first on each line) and `lpstat -p PRINTER`.
pub fn job(active: &str, printer: &str, id: &str) -> Job {
    let queued = active.lines().any(|line| line.split_whitespace().next() == Some(id));
    if !queued {
        return Job::Gone;
    }
    match states(printer).into_iter().next().map(|(_, state)| state) {
        Some(State::Stopped(why)) => Job::Held(why),
        _ if printer.lines().any(|line| line.contains(&format!("now printing {id}."))) => Job::Printing,
        _ => Job::Queued,
    }
}

/// Asks CUPS where a job is.
pub fn follow(cups: &impl Run, printer: &str, id: &str) -> Result<Job, String> {
    let active = cups.run("lpstat", &args(&["-o", printer]))?;
    let state = cups.run("lpstat", &args(&["-p", printer])).unwrap_or_default();
    Ok(job(&active, &state, id))
}

/// Takes a job out of the queue.
pub fn cancel(cups: &impl Run, id: &str) -> Result<(), String> {
    cups.run("cancel", &args(&[id])).map(|_| ())
}

#[cfg(test)]
mod tests {
    //! The fixtures are written by hand from CUPS's man pages (`lpstat(1)`,
    //! `lpoptions(1)`, `lp(1)`) and its English messages, not captured from
    //! a real printer: the author's machine is where they get checked.

    use std::cell::RefCell;

    use super::*;

    /// A stand-in CUPS: the answer for each command line, and every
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
        fn run(&self, program: &str, args: &[String]) -> Result<String, String> {
            let line = std::iter::once(program.to_owned()).chain(args.iter().cloned()).collect::<Vec<_>>().join(" ");
            self.asked.borrow_mut().push(line.clone());
            self.answers
                .iter()
                .find(|(known, _)| *known == line)
                .map_or_else(|| Err(format!("{program}: not answered")), |(_, answer)| answer.clone())
        }
    }

    const LPSTAT_E: &str = "Canon_MF743C\nOffice\nOld_Laser\nKitchen_Inkjet\n";

    const LPSTAT_P: &str = "printer Canon_MF743C is idle.  enabled since Mon 23 Nov 2026 10:00:01 AM
printer Office now printing Office-12.  enabled since Mon 23 Nov 2026 10:02:11 AM
\tWaiting for job to complete.
printer Old_Laser disabled since Mon 23 Nov 2026 09:00:00 AM -
\tMedia empty
";

    const LPOPTIONS: &str = "PageSize/Media Size: Letter Legal Executive *A4 A5 4x6 5x7 Env10 EnvDL
MediaType/Media Type: *Stationery Photo
ColorModel/Output Mode: *RGB Gray
cupsPrintQuality/Print Quality: Draft *Normal High
Duplex/2-Sided Printing: *None DuplexNoTumble DuplexTumble
Resolution/Resolution: *600x600dpi 1200x1200dpi
";

    #[test]
    fn the_printers_are_every_destination_with_its_state() {
        let cups = Fake::default()
            .answer("lpstat -e", Ok(LPSTAT_E))
            .answer("lpstat -p", Ok(LPSTAT_P))
            .answer("lpstat -d", Ok("system default destination: Office\n"));
        let (printers, default) = printers(&cups).expect("listed");
        assert_eq!(
            printers,
            [
                Printer { name: "Canon_MF743C".to_owned(), state: State::Ready },
                Printer { name: "Office".to_owned(), state: State::Printing },
                Printer { name: "Old_Laser".to_owned(), state: State::Stopped("Media empty".to_owned()) },
                Printer { name: "Kitchen_Inkjet".to_owned(), state: State::Found },
            ]
        );
        assert_eq!(default.as_deref(), Some("Office"));
        assert_eq!(printers[2].state.words(), "stopped: Media empty");
        assert!(!printers[2].state.ready() && printers[3].state.ready());
    }

    #[test]
    fn no_printers_and_no_default_is_an_empty_list() {
        let cups = Fake::default()
            .answer("lpstat -e", Ok(""))
            .answer("lpstat -p", Ok(""))
            .answer("lpstat -d", Ok("no system default destination\n"));
        assert_eq!(printers(&cups), Ok((Vec::new(), None)));
    }

    #[test]
    fn a_stopped_scheduler_is_said_plainly() {
        assert_eq!(
            plain("lpstat", "lpstat: Scheduler is not running.\n"),
            "The printing service (CUPS) isn't running."
        );
        assert_eq!(plain("lp", "lp: The printer or class does not exist.\n"), "The printer or class does not exist.");
        assert_eq!(plain("cancel", "cancel: Job #12 does not exist\n"), "Job #12 does not exist.");
        let cups = Fake::default().answer("lpstat -e", Err("The printing service (CUPS) isn't running."));
        assert_eq!(printers(&cups), Err("The printing service (CUPS) isn't running.".to_owned()));
    }

    #[test]
    fn a_printers_options_give_its_papers_colour_quality_and_resolution() {
        let caps = capabilities(&options(LPOPTIONS));
        assert_eq!(caps.papers, ["Letter", "Legal", "Executive", "A4", "A5", "4x6", "5x7", "Env10", "EnvDL"]);
        assert!(caps.colour);
        let quality = caps.quality.expect("quality");
        assert_eq!(quality.key, "cupsPrintQuality");
        assert_eq!(quality.choices, ["Draft", "Normal", "High"]);
        assert_eq!(quality.default.as_deref(), Some("Normal"));
        assert_eq!(caps.dpi, 600.0);
    }

    #[test]
    fn a_grey_printer_offers_no_colour_and_a_bare_one_renders_at_300() {
        let grey = capabilities(&options("ColorModel/Output Mode: *Gray\nPageSize/Media Size: *Letter\n"));
        assert!(!grey.colour);
        assert_eq!(grey.quality, None);
        assert_eq!(grey.dpi, DPI);
        let ipp = capabilities(&options(
            "print-color-mode/Color Mode: *color monochrome\nprint-quality/Print Quality: 3 *4 5\nResolution/Resolution: *2400dpi\n",
        ));
        assert!(ipp.colour);
        let quality = ipp.quality.expect("quality");
        assert_eq!(quality.choices.iter().map(|c| quality.label(c)).collect::<Vec<_>>(), ["Draft", "Normal", "High"]);
        assert_eq!(ipp.dpi, MOST_DPI, "never finer than 600");
    }

    fn order() -> Order {
        Order {
            printer: "Canon_MF743C".to_owned(),
            title: "harbour.png".to_owned(),
            file: PathBuf::from("/tmp/zyme-print-1-0.pdf"),
            paper: "Letter".to_owned(),
            colour: Some(false),
            copies: 2,
            quality: Some(("cupsPrintQuality".to_owned(), "High".to_owned())),
        }
    }

    #[test]
    fn lp_is_given_the_printer_copies_paper_colour_and_quality_and_no_scaling() {
        assert_eq!(
            lp_args(&order()),
            [
                "-d",
                "Canon_MF743C",
                "-n",
                "2",
                "-t",
                "harbour.png",
                "-o",
                "media=Letter",
                "-o",
                "print-scaling=none",
                "-o",
                "print-color-mode=monochrome",
                "-o",
                "cupsPrintQuality=High",
                "/tmp/zyme-print-1-0.pdf",
            ]
        );
        let plain = Order { colour: None, quality: None, copies: 500, ..order() };
        assert_eq!(
            lp_args(&plain),
            [
                "-d",
                "Canon_MF743C",
                "-n",
                "99",
                "-t",
                "harbour.png",
                "-o",
                "media=Letter",
                "-o",
                "print-scaling=none",
                "/tmp/zyme-print-1-0.pdf"
            ]
        );
    }

    #[test]
    fn a_submitted_job_is_known_by_its_request_id() {
        let line = "lp -d Canon_MF743C -n 2 -t harbour.png -o media=Letter -o print-scaling=none -o print-color-mode=monochrome -o cupsPrintQuality=High /tmp/zyme-print-1-0.pdf";
        let cups = Fake::default().answer(line, Ok("request id is Canon_MF743C-42 (1 file(s))\n"));
        assert_eq!(submit(&cups, &order()), Ok("Canon_MF743C-42".to_owned()));
        assert_eq!(cups.asked.borrow().as_slice(), [line]);
        let refused = Fake::default().answer(line, Err("The printer or class does not exist."));
        assert_eq!(submit(&refused, &order()), Err("The printer or class does not exist.".to_owned()));
    }

    #[test]
    fn a_job_is_followed_from_queued_to_printing_to_gone() {
        let active = "Office-12               user           1048576   Mon 23 Nov 2026 10:02:11 AM\nOffice-13               user            204800   Mon 23 Nov 2026 10:03:00 AM\n";
        let idle = "printer Office is idle.  enabled since Mon 23 Nov 2026 10:00:00 AM\n";
        let busy = "printer Office now printing Office-12.  enabled since Mon 23 Nov 2026 10:02:11 AM\n";
        let stopped = "printer Office disabled since Mon 23 Nov 2026 10:05:00 AM -\n\tPaper jam\n";
        assert_eq!(job(active, idle, "Office-13"), Job::Queued);
        assert_eq!(job(active, busy, "Office-13"), Job::Queued, "another job is printing");
        assert_eq!(job(active, busy, "Office-12"), Job::Printing);
        assert_eq!(job(active, stopped, "Office-13"), Job::Held("Paper jam".to_owned()));
        assert_eq!(job(active, idle, "Office-1"), Job::Gone, "Office-1 isn't Office-12");
        assert_eq!(job("", idle, "Office-13"), Job::Gone);

        let cups = Fake::default()
            .answer("lpstat -o Office", Ok(active))
            .answer("lpstat -p Office", Ok(busy))
            .answer("cancel Office-12", Ok(""));
        assert_eq!(follow(&cups, "Office", "Office-12"), Ok(Job::Printing));
        assert_eq!(cancel(&cups, "Office-12"), Ok(()));
        assert_eq!(cups.asked.borrow().last().map(String::as_str), Some("cancel Office-12"));
    }
}
