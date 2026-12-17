//! Zyme Lite's window as state, with no toolkit in it ([404],
//! `apps/lite.md`): where the window is ([`Phase`]), what it asks the
//! worker to do ([`Job`]), what the worker says back ([`Event`]), and the
//! words it shows. `window.rs` puts it on screen; [`work`] is the worker.
//!
//! *One worker, one thing at a time.* The first-open check, the download,
//! the blending and the removal all run on one thread of their own, in
//! turn, so the window stays live and the engine, loaded once, is kept
//! between pictures (and dropped before the models are removed). Stop is a
//! flag the worker reads between pictures, and every megabyte of a download.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use image::RgbImage;
use zyme_lite::models::{self, OnDisk, Progress};
use zyme_lite::{Engine, Error, PROMPT, Picker, Settings};

/// The RAM a blend runs slowly below and won't run below, in GB: the
/// `.desktop` file's `X-Zyme-Wants-RAM` and `X-Zyme-Needs-RAM`, which Hello
/// reads, set from the ONNX engine's measured peak (5.0–5.2 GB a blend,
/// `apps/lite.md` §6) with room for the desktop beside it.
pub const WANTS_RAM: f64 = 8.0;
pub const NEEDS_RAM: f64 = 6.0;

/// Where the window is.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// The first-open check runs.
    Checking,
    /// The files aren't all there: the prompt asks to download them.
    Prompt(OnDisk),
    /// The download runs; the last word heard of it.
    Fetching(Option<Progress>),
    /// The download failed or was stopped.
    Failed { failure: Failure, said: String },
    /// The files are there: Start.
    Ready,
    /// The models are being removed.
    Removing,
}

/// What a failed download comes to, for the words and the buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// No network, or no answer.
    Offline,
    /// The host answered no: a private release without a token, most likely.
    Refused,
    /// Stopped by the person.
    Stopped,
    /// Anything else.
    Other,
}

impl Failure {
    pub fn of(error: &Error) -> Failure {
        match error {
            Error::Refused { .. } => Failure::Refused,
            Error::Unreachable { .. } => Failure::Offline,
            Error::Stopped => Failure::Stopped,
            _ => Failure::Other,
        }
    }
}

/// What the worker is asked to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// The first-open check: ONNX Runtime, then the files.
    Check,
    /// The download.
    Fetch,
    /// Blends until stopped.
    Run(Run),
    /// Takes the models away.
    Remove,
}

/// A run's settings, fixed at Start.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub threads: usize,
    pub input: PathBuf,
    pub output: PathBuf,
    /// Other apps' outputs, left out of the draw.
    pub skip: Vec<PathBuf>,
}

/// What the worker says.
#[derive(Debug)]
pub enum Event {
    /// Whether ONNX Runtime loads here, and if not, why.
    Runtime(Result<(), String>),
    Checked(Result<OnDisk, Error>),
    Progress(Progress),
    Fetched(Result<(), Error>),
    /// The engine is loading (the first picture of a run, or another count).
    Loading,
    /// Two pictures in hand, being blended.
    Blending {
        a: PathBuf,
        b: PathBuf,
    },
    /// One made and saved.
    Made {
        path: PathBuf,
        picture: RgbImage,
        skipped: usize,
    },
    /// The run is over: stopped (`Ok`), or why it couldn't go on.
    Ended(Result<(), Error>),
    Removed(Result<u64, Error>),
}

/// The window's state.
#[derive(Debug)]
pub struct Lite {
    /// Why ONNX Runtime can't be loaded here, once the check has found it
    /// can't: Zyme Lite stays, says so, and doesn't Start.
    pub runtime: Option<String>,
    pub phase: Phase,
    pub running: bool,
    /// Stop was asked, and takes effect after the picture in hand.
    pub stopping: bool,
    /// Stop was asked of the download.
    pub stopping_download: bool,
    /// Pictures made since the window opened.
    pub count: u32,
    /// The last one made, as saved.
    pub last: Option<PathBuf>,
    pub status: String,
    /// The Threads control.
    pub threads: usize,
}

impl Lite {
    pub fn new(threads: usize) -> Lite {
        Lite {
            runtime: None,
            phase: Phase::Checking,
            running: false,
            stopping: false,
            stopping_download: false,
            count: 0,
            last: None,
            status: String::new(),
            threads,
        }
    }

    /// The first job: the check at open.
    pub fn open(&self) -> Job {
        Job::Check
    }

    /// Download (or Try again) from the prompt or a failure.
    pub fn download(&mut self) -> Option<Job> {
        if !matches!(self.phase, Phase::Prompt(_) | Phase::Failed { .. }) {
            return None;
        }
        self.phase = Phase::Fetching(None);
        self.stopping_download = false;
        Some(Job::Fetch)
    }

    /// Start: a run with the folders as they are now.
    pub fn start(&mut self, input: PathBuf, output: PathBuf, skip: Vec<PathBuf>) -> Option<Job> {
        if !self.can_start() {
            return None;
        }
        self.running = true;
        self.stopping = false;
        self.status = "Starting…".into();
        Some(Job::Run(Run { threads: self.threads, input, output, skip }))
    }

    /// Start is offered once the files are in place, nothing runs, and
    /// ONNX Runtime wasn't found missing.
    pub fn can_start(&self) -> bool {
        self.phase == Phase::Ready && !self.running && self.runtime.is_none()
    }

    /// Stop: the picture in hand is finished first. Returns whether to
    /// raise the worker's flag.
    pub fn stop(&mut self) -> bool {
        if !self.running || self.stopping {
            return false;
        }
        self.stopping = true;
        self.status = "Stopping after the picture in hand…".into();
        true
    }

    /// Stop of the download. Returns whether to raise the worker's flag.
    pub fn stop_download(&mut self) -> bool {
        if !matches!(self.phase, Phase::Fetching(_)) || self.stopping_download {
            return false;
        }
        self.stopping_download = true;
        true
    }

    /// Whether Remove is offered: there's something to remove, and nothing
    /// is using it.
    pub fn can_remove(&self) -> bool {
        !self.running && matches!(self.phase, Phase::Ready | Phase::Prompt(_) | Phase::Failed { .. })
    }

    pub fn remove(&mut self) -> Option<Job> {
        if !self.can_remove() {
            return None;
        }
        self.phase = Phase::Removing;
        Some(Job::Remove)
    }

    /// Takes in what the worker said; what to ask of it next, if anything.
    pub fn heard(&mut self, event: Event) -> Option<Job> {
        match event {
            Event::Runtime(Ok(())) => self.runtime = None,
            Event::Runtime(Err(why)) => {
                self.status = RUNTIME_MISSING.into();
                self.runtime = Some(why);
            }
            Event::Checked(Ok(on_disk)) => {
                self.phase = if on_disk.ready() { Phase::Ready } else { Phase::Prompt(on_disk) };
            }
            Event::Checked(Err(e)) => {
                self.phase = Phase::Failed { failure: Failure::Other, said: format!("Couldn't check the files: {e}") };
            }
            Event::Progress(progress) => {
                if matches!(self.phase, Phase::Fetching(_)) {
                    self.phase = Phase::Fetching(Some(progress));
                }
            }
            Event::Fetched(Ok(())) => {
                self.phase = Phase::Ready;
                self.status = match self.runtime {
                    None => "The engine's files are in place and checked.".into(),
                    Some(_) => RUNTIME_MISSING.into(),
                };
            }
            Event::Fetched(Err(e)) => {
                self.phase = Phase::Failed { failure: Failure::of(&e), said: e.to_string() };
            }
            Event::Loading => self.status = "Loading the engine (ONNX Runtime)…".into(),
            Event::Blending { a, b } => {
                self.status = format!("Blending {} and {}…", file_name(&a), file_name(&b));
            }
            Event::Made { path, skipped, .. } => {
                self.count += 1;
                self.status = match skipped {
                    0 => format!("Saved {}", file_name(&path)),
                    1 => format!("Saved {} (passed over a file that is no picture)", file_name(&path)),
                    n => format!("Saved {} (passed over {n} files that are no pictures)", file_name(&path)),
                };
                self.last = Some(path);
            }
            Event::Ended(done) => {
                self.running = false;
                self.stopping = false;
                self.status = match done {
                    Ok(()) => format!("Stopped. {} made.", made(self.count)),
                    Err(e) => format!("Stopped: {e}"),
                };
            }
            Event::Removed(done) => {
                self.phase = Phase::Checking;
                self.status = match done {
                    Ok(freed) => format!("Removed the models: {} freed.", gb(freed)),
                    Err(e) => format!("Couldn't remove all of the models: {e}"),
                };
                return Some(Job::Check);
            }
        }
        None
    }

    /// The prompt's or the failure's heading and words.
    pub fn words(&self, models: &str) -> (String, String) {
        match &self.phase {
            Phase::Checking => ("CHECKING THE ENGINE'S FILES".into(), CHECKING.into()),
            Phase::Prompt(on_disk) => ("ZYME LITE NEEDS ITS ENGINE'S FILES".into(), prompt_words(on_disk, models)),
            Phase::Fetching(_) => ("DOWNLOADING".into(), FETCHING.into()),
            Phase::Failed { failure, said } => failure_words(*failure, said),
            Phase::Ready => (String::new(), String::new()),
            Phase::Removing => ("REMOVING THE MODELS".into(), "Deleting Zyme Lite's models from this machine…".into()),
        }
    }

    /// The first button's words: Download, or Try again after a failure.
    pub fn primary_text(&self) -> &'static str {
        match &self.phase {
            Phase::Failed { failure: Failure::Stopped, .. } => "Download",
            Phase::Failed { .. } => "Try again",
            _ => "Download",
        }
    }

    /// Under Threads: the default here, and when a change takes effect.
    pub fn threads_note(&self, default: usize) -> String {
        format!(
            "This machine's default is {default} (half its cores, at most 8). A change takes effect at the next Start."
        )
    }

    /// The engine's line in the column: ONNX Runtime, or why it can't run.
    pub fn engine_line(&self) -> String {
        match &self.runtime {
            None => "ONNX Runtime, on the CPU".into(),
            Some(why) => format!("Zyme Lite can't blend here. {why}"),
        }
    }
}

/// The status line where ONNX Runtime can't be loaded: Zyme Lite stays in
/// the suite and says plainly why it can't run (principle 10); the whole
/// reason is under ENGINE.
pub const RUNTIME_MISSING: &str =
    "Zyme Lite can't run here: ONNX Runtime isn't installed (the zyme-onnxruntime package).";

const CHECKING: &str = "Zyme Lite is checking that ONNX Runtime and its files are in place, and that the files are \
                        the ones pinned. The first time, this takes a few seconds.";

const FETCHING: &str = "From Zyme's GitHub release, each file checked against its pinned SHA-256 as it arrives. Stop \
                        keeps what came down; Download takes it up again.";

fn prompt_words(on_disk: &OnDisk, models: &str) -> String {
    let what = "Stable Diffusion 1.5 with the LCM LoRA fused in, exported for ONNX Runtime, TAESD's decoder and SD \
                1.5's text encoder, from Zyme's own GitHub release";
    let size = if on_disk.to_fetch == on_disk.total {
        format!("about {}", gb(on_disk.to_fetch))
    } else {
        format!("about {} still to come, of {}", gb(on_disk.to_fetch), gb(on_disk.total))
    };
    let mismatched = match on_disk.mismatched.len() {
        0 => String::new(),
        1 => format!(" {} is there but isn't the file pinned, so it comes down again.", on_disk.mismatched[0]),
        n => format!(" {n} files are there but aren't the ones pinned, so they come down again."),
    };
    format!(
        "To blend pictures on this machine, Zyme Lite downloads its models: {what}. That is {size}, into {models}.{mismatched} \
         It needs the network this once: every file is checked against its pinned SHA-256, and a download stopped is \
         taken up where it stopped. The models come under their own licences, which you can read here: SD 1.5's \
         CreativeML Open RAIL-M, the LCM LoRA's CreativeML Open RAIL++-M and TAESD's MIT. The first two restrict what the \
         models may be used for (paragraph 5 and Attachment A of each); using the models means agreeing to that."
    )
}

fn failure_words(failure: Failure, said: &str) -> (String, String) {
    match failure {
        Failure::Offline => (
            "NO NETWORK".into(),
            format!(
                "Zyme Lite can't reach GitHub: this machine seems to have no network. Connect it and try again; what \
                 came down is kept. ({said})"
            ),
        ),
        Failure::Refused => (
            "THE RELEASE CAN'T BE REACHED".into(),
            format!(
                "GitHub won't give out the release that holds the engine's files. While Zyme's repository is private, \
                 it answers only a token in {} in Zyme Lite's environment. ({said})",
                models::TOKEN_VAR
            ),
        ),
        Failure::Stopped => (
            "DOWNLOAD STOPPED".into(),
            "What came down is kept: Download takes it up where it stopped, and no finished file comes down twice."
                .into(),
        ),
        Failure::Other => ("THE DOWNLOAD DIDN'T FINISH".into(), format!("{said}. Try again to take it up.")),
    }
}

/// The download's file, and its bytes done, for the window.
pub fn progress_lines(progress: Option<&Progress>) -> (String, String, f32) {
    let Some(p) = progress else { return ("Starting…".into(), String::new(), 0.0) };
    let mb = |bytes: u64| (bytes as f64 / 1e6).round() as u64;
    let fraction = if p.total > 0 { p.done as f64 / p.total as f64 } else { 0.0 };
    (
        p.name.to_owned(),
        format!("{} of {} MB · {} of {} in all", mb(p.file_done), mb(p.bytes), gb(p.done), gb(p.total)),
        fraction as f32,
    )
}

/// Bytes as GB, one decimal: `4.1 GB`.
pub fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

fn made(count: u32) -> String {
    match count {
        0 => "None".into(),
        1 => "1 picture".into(),
        n => format!("{n} pictures"),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// What the window says of this machine's memory, as Hello says it: `None`
/// when there's enough or it isn't known, else the words and whether it
/// won't run (rather than may be slow). A machine's nominal size reports
/// less than it is, so seven eighths of a floor counts as having it.
pub fn memory_words(ram: Option<u64>) -> Option<(String, bool)> {
    let ram = ram?;
    const GIB: f64 = (1u64 << 30) as f64;
    let has = |gb: f64| ram as f64 >= gb * GIB * 7.0 / 8.0;
    let here = format!("{:.1} GB", ram as f64 / GIB);
    if !has(NEEDS_RAM) {
        return Some((
            format!(
                "This machine has {here} of memory, and a blend holds about 5 GB: Zyme Lite won't run well here (it \
                 needs {NEEDS_RAM} GB). You can still try."
            ),
            true,
        ));
    }
    if !has(WANTS_RAM) {
        return Some((
            format!("This machine has {here} of memory: Zyme Lite may be slow here (it wants {WANTS_RAM} GB)."),
            false,
        ));
    }
    None
}

/// The worker: one job after another until the window goes. `stop` is
/// raised by Stop, and lowered here as each job begins.
pub fn work(jobs: &mpsc::Receiver<Job>, stop: &Arc<AtomicBool>, models: &Path, send: impl Fn(Event)) {
    let mut engine: Option<Engine> = None;
    let mut picker = Picker::new();
    while let Ok(job) = jobs.recv() {
        stop.store(false, Ordering::SeqCst);
        match job {
            Job::Check => {
                send(Event::Runtime(zyme_onnx::available().map_err(|why| why.to_string())));
                send(Event::Checked(models::check(models, None)));
            }
            Job::Fetch => {
                // A word for each file's start and every 16 MB: enough for
                // the bytes to move, not a redraw a megabyte.
                let mut said: Option<(&str, u64)> = None;
                let done = models::fetch_engine(models, None, stop, |progress| {
                    let now = (progress.name, progress.file_done >> 24);
                    if said != Some(now) || progress.file_done == progress.bytes {
                        said = Some(now);
                        send(Event::Progress(*progress));
                    }
                });
                send(Event::Fetched(done));
            }
            Job::Run(run) => {
                let ended = blend_until_stopped(&run, stop, models, &mut engine, &mut picker, &send);
                send(Event::Ended(ended));
            }
            Job::Remove => {
                // Dropped first: nothing holds the files while they go.
                engine = None;
                send(Event::Removed(models::remove(models, None)));
            }
        }
    }
}

/// Start's loop: two pictures drawn, blended, saved, until `stop` is raised
/// (checked between pictures, so the one in hand is finished) or something
/// fails. The engine is loaded at the first picture and kept, loaded again
/// only for another thread count.
fn blend_until_stopped(
    run: &Run,
    stop: &AtomicBool,
    models: &Path,
    engine: &mut Option<Engine>,
    picker: &mut Picker,
    send: &impl Fn(Event),
) -> Result<(), Error> {
    while !stop.load(Ordering::SeqCst) {
        let pair = picker.pair(&run.input, &run.skip)?;
        let stale = engine.as_ref().is_none_or(|loaded| loaded.threads() != run.threads);
        if stale {
            send(Event::Loading);
            // The old one goes first, so two are never held at once.
            *engine = None;
            *engine = Some(Engine::load_with(models, PROMPT, None, run.threads)?);
        }
        let Some(loaded) = engine.as_ref() else { continue };
        let ((a, picture_a), (b, picture_b)) = (pair.a, pair.b);
        send(Event::Blending { a: a.clone(), b: b.clone() });
        let picture = loaded.blend(&picture_a, &picture_b, &Settings::seeded(fastrand::u64(..1 << 31)))?;
        let path = crate::write(&run.output, &a, &b, &picture)?;
        send(Event::Made { path, picture, skipped: pair.skipped.len() });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_disk(missing: &[&'static str], to_fetch: u64) -> OnDisk {
        OnDisk { missing: missing.to_vec(), mismatched: Vec::new(), to_fetch, total: 4_074_047_154 }
    }

    #[test]
    fn files_in_place_go_straight_to_the_window() {
        let mut lite = Lite::new(4);
        assert_eq!(lite.open(), Job::Check);
        assert!(!lite.can_start(), "not while checking");
        lite.heard(Event::Checked(Ok(OnDisk { total: 4_074_047_154, ..OnDisk::default() })));
        assert_eq!(lite.phase, Phase::Ready);
        assert!(lite.can_start());
    }

    #[test]
    fn missing_files_ask_first_with_size_place_and_licences() {
        let mut lite = Lite::new(4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx.data"], 4_074_047_154))));
        assert!(matches!(lite.phase, Phase::Prompt(_)));
        let (heading, words) = lite.words("~/.local/share/zyme/lite/models");
        assert!(heading.contains("NEEDS"), "{heading}");
        for said in [
            "4.1 GB",
            "~/.local/share/zyme/lite/models",
            "network",
            "Open RAIL-M",
            "MIT",
            "SHA-256",
            "restrict",
            "agreeing",
        ] {
            assert!(words.contains(said), "{said} in {words}");
        }
        assert_eq!(lite.download(), Some(Job::Fetch));
        assert_eq!(lite.download(), None, "one download at a time");
        assert!(!lite.can_start() && !lite.can_remove());
    }

    #[test]
    fn a_mismatched_file_is_said_and_fetched_again() {
        let mut lite = Lite::new(4);
        let found =
            OnDisk { mismatched: vec!["unet.onnx"], to_fetch: 468_702, total: 4_074_047_154, ..OnDisk::default() };
        lite.heard(Event::Checked(Ok(found)));
        let (_, words) = lite.words("m");
        assert!(words.contains("unet.onnx is there but isn't the file pinned"), "{words}");
        assert!(words.contains("still to come"), "{words}");
    }

    #[test]
    fn a_refused_fetch_names_the_token_and_offers_try_again() {
        let mut lite = Lite::new(4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx"], 1))));
        lite.download();
        let refused =
            Error::Refused { file: "unet.onnx".into(), url: "u".into(), reason: "GitHub answered 404".into() };
        assert_eq!(lite.heard(Event::Fetched(Err(refused))), None);
        let (heading, words) = lite.words("m");
        assert_eq!(heading, "THE RELEASE CAN'T BE REACHED");
        assert!(words.contains(models::TOKEN_VAR) && !words.contains("candle"), "{words}");
        assert_eq!(lite.primary_text(), "Try again");
        assert_eq!(lite.download(), Some(Job::Fetch));
    }

    #[test]
    fn without_onnx_runtime_it_stays_and_says_why_it_cant_run() {
        let mut lite = Lite::new(4);
        let why = "ONNX Runtime can't be loaded (libonnxruntime.so.1: cannot open shared object file)";
        lite.heard(Event::Runtime(Err(why.into())));
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        assert_eq!(lite.phase, Phase::Ready, "the files are still checked and kept");
        assert!(!lite.can_start(), "but nothing blends");
        assert!(lite.start("/in".into(), "/out".into(), Vec::new()).is_none());
        assert_eq!(lite.status, RUNTIME_MISSING);
        assert!(lite.engine_line().contains("can't be loaded") && lite.engine_line().contains(why));
        // The library put in place and the window opened again: it runs.
        lite.heard(Event::Runtime(Ok(())));
        assert!(lite.can_start());
        assert_eq!(lite.engine_line(), "ONNX Runtime, on the CPU");
    }

    #[test]
    fn no_network_says_so() {
        let mut lite = Lite::new(4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx"], 1))));
        lite.download();
        let offline = Error::Unreachable { file: "f".into(), url: "u".into(), reason: "Connection refused".into() };
        lite.heard(Event::Fetched(Err(offline)));
        assert_eq!(lite.words("m").0, "NO NETWORK");
        assert_eq!(lite.download(), Some(Job::Fetch), "Try again");
    }

    #[test]
    fn a_stopped_download_is_taken_up_again() {
        let mut lite = Lite::new(4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx"], 1))));
        lite.download();
        let progress = Progress { name: "unet.onnx.data", bytes: 100, file_done: 40, done: 40, total: 200 };
        lite.heard(Event::Progress(progress));
        let (name, bytes, fraction) = progress_lines(match &lite.phase {
            Phase::Fetching(progress) => progress.as_ref(),
            _ => None,
        });
        assert_eq!((name.as_str(), fraction), ("unet.onnx.data", 0.2));
        assert!(bytes.starts_with("0 of 0 MB"), "{bytes}");
        assert!(lite.stop_download());
        assert!(!lite.stop_download(), "once");
        lite.heard(Event::Fetched(Err(Error::Stopped)));
        assert_eq!(lite.words("m").0, "DOWNLOAD STOPPED");
        assert_eq!(lite.primary_text(), "Download");
        assert!(lite.download().is_some());
        lite.heard(Event::Fetched(Ok(())));
        assert_eq!(lite.phase, Phase::Ready);
    }

    #[test]
    fn start_runs_until_stop_and_counts() {
        let mut lite = Lite::new(6);
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        let Some(Job::Run(run)) = lite.start("/in".into(), "/out".into(), Vec::new()) else { panic!("no run") };
        assert_eq!(run.threads, 6);
        assert!(lite.start("/in".into(), "/out".into(), Vec::new()).is_none(), "one run at a time");
        assert!(!lite.can_remove(), "not while it runs");
        lite.heard(Event::Made { path: "/out/a+b-1.png".into(), picture: RgbImage::new(1, 1), skipped: 1 });
        assert_eq!(lite.count, 1);
        assert!(lite.status.contains("a+b-1.png") && lite.status.contains("no picture"), "{}", lite.status);
        assert!(lite.stop());
        assert!(!lite.stop(), "once");
        lite.heard(Event::Ended(Ok(())));
        assert!(!lite.running && lite.can_start());
        assert_eq!(lite.status, "Stopped. 1 picture made.");
    }

    #[test]
    fn fewer_than_two_pictures_ends_the_run_in_words() {
        let mut lite = Lite::new(4);
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        lite.start("/in".into(), "/out".into(), Vec::new());
        let too_few = Error::Picture("/in has fewer than two pictures: Zyme Lite needs two to blend".into());
        lite.heard(Event::Ended(Err(too_few)));
        assert!(!lite.running);
        assert!(lite.status.contains("fewer than two pictures"), "{}", lite.status);
    }

    #[test]
    fn removing_the_models_checks_again() {
        let mut lite = Lite::new(4);
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        assert_eq!(lite.remove(), Some(Job::Remove));
        assert_eq!(lite.heard(Event::Removed(Ok(4_100_000_000))), Some(Job::Check));
        assert!(lite.status.contains("4.1 GB"), "{}", lite.status);
    }

    #[test]
    fn threads_say_when_a_change_takes_effect() {
        let mut lite = Lite::new(4);
        lite.threads = 2;
        assert!(lite.threads_note(4).contains("default is 4") && lite.threads_note(4).contains("next Start"));
    }

    #[test]
    fn memory_is_said_as_hello_says_it() {
        const GIB: u64 = 1 << 30;
        assert_eq!(memory_words(None), None);
        assert_eq!(memory_words(Some(16 * GIB)), None);
        // A nominal 8 GB machine reports 7.6: enough.
        assert_eq!(memory_words(Some(7_600_000_000)), None);
        let (slow, wont) = memory_words(Some(6 * GIB)).expect("a word");
        assert!(slow.contains("may be slow") && !wont, "{slow}");
        let (short, wont) = memory_words(Some(4 * GIB)).expect("a word");
        assert!(short.contains("won't run") && short.contains("still try") && wont, "{short}");
    }

    #[test]
    fn the_desktop_file_says_the_same_ram() {
        let desktop = include_str!("../zyme-lite.desktop");
        assert!(desktop.contains(&format!("\nX-Zyme-Wants-RAM={WANTS_RAM}\n")));
        assert!(desktop.contains(&format!("\nX-Zyme-Needs-RAM={NEEDS_RAM}\n")));
        assert!(desktop.contains("\nExec=zyme-lite\n"));
    }
}
