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
use zyme_lite::{Backend, Engine, Error, PROMPT, Picker, Settings};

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
    /// The host answered no: for the ONNX files, the fallback is offered.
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
    /// The first-open check.
    Check(Backend),
    /// The download.
    Fetch(Backend),
    /// Blends until stopped.
    Run(Run),
    /// Takes the models away.
    Remove,
}

/// A run's settings, fixed at Start.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub backend: Backend,
    pub threads: usize,
    pub input: PathBuf,
    pub output: PathBuf,
    /// Other apps' outputs, left out of the draw.
    pub skip: Vec<PathBuf>,
}

/// What the worker says.
#[derive(Debug)]
pub enum Event {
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
    pub engine: Backend,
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
    /// The count candle was held to at this start: candle keeps it until
    /// the next (`zyme_lite::threads::hold_candle_to`).
    pub held: usize,
}

impl Lite {
    pub fn new(engine: Backend, threads: usize) -> Lite {
        Lite {
            engine,
            phase: Phase::Checking,
            running: false,
            stopping: false,
            stopping_download: false,
            count: 0,
            last: None,
            status: String::new(),
            threads,
            held: threads,
        }
    }

    /// The first job: the check at open.
    pub fn open(&self) -> Job {
        Job::Check(self.engine)
    }

    /// Download (or Try again) from the prompt or a failure.
    pub fn download(&mut self) -> Option<Job> {
        if !matches!(self.phase, Phase::Prompt(_) | Phase::Failed { .. }) {
            return None;
        }
        self.phase = Phase::Fetching(None);
        self.stopping_download = false;
        Some(Job::Fetch(self.engine))
    }

    /// Whether the failure on screen offers the fallback engine: a refusal
    /// of the ONNX files, and candle not yet chosen.
    pub fn offers_fallback(&self) -> bool {
        matches!(self.phase, Phase::Failed { failure: Failure::Refused, .. }) && self.engine == Backend::Ort
    }

    /// The fallback taken: candle, whose files are checked next (the
    /// window saves the choice). Never taken unasked.
    pub fn take_fallback(&mut self) -> Option<Job> {
        if !self.offers_fallback() {
            return None;
        }
        self.engine = Backend::Candle;
        self.phase = Phase::Checking;
        Some(Job::Check(self.engine))
    }

    /// Start: a run with the folders as they are now.
    pub fn start(&mut self, input: PathBuf, output: PathBuf, skip: Vec<PathBuf>) -> Option<Job> {
        if !self.can_start() {
            return None;
        }
        self.running = true;
        self.stopping = false;
        self.status = "Starting…".into();
        Some(Job::Run(Run { backend: self.engine, threads: self.threads, input, output, skip }))
    }

    pub fn can_start(&self) -> bool {
        self.phase == Phase::Ready && !self.running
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
                self.status = "The engine's files are in place and checked.".into();
            }
            Event::Fetched(Err(e)) => {
                self.phase = Phase::Failed { failure: Failure::of(&e), said: e.to_string() };
            }
            Event::Loading => self.status = format!("Loading the engine ({})…", engine_name(self.engine)),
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
                self.engine = default_engine();
                self.phase = Phase::Checking;
                self.status = match done {
                    Ok(freed) => format!("Removed the models: {} freed.", gb(freed)),
                    Err(e) => format!("Couldn't remove all of the models: {e}"),
                };
                return Some(Job::Check(self.engine));
            }
        }
        None
    }

    /// The prompt's or the failure's heading and words.
    pub fn words(&self, models: &str) -> (String, String) {
        match &self.phase {
            Phase::Checking => ("CHECKING THE ENGINE'S FILES".into(), checking_words(self.engine)),
            Phase::Prompt(on_disk) => {
                ("ZYME LITE NEEDS ITS ENGINE'S FILES".into(), prompt_words(self.engine, on_disk, models))
            }
            Phase::Fetching(_) => ("DOWNLOADING".into(), fetching_words(self.engine)),
            Phase::Failed { failure, said } => failure_words(self.engine, *failure, said),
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
        let default = format!("This machine's default is {default} (half its cores, at most 8).");
        match self.engine {
            Backend::Ort => format!("{default} A change takes effect at the next Start."),
            Backend::Candle if self.threads != self.held => format!(
                "{default} candle keeps the count it opened with ({}): the change takes effect the next time Zyme \
                 Lite opens.",
                self.held
            ),
            Backend::Candle => format!("{default} With candle, a change takes effect the next time Zyme Lite opens."),
        }
    }
}

/// The engine the window uses unless the fallback was taken: ONNX Runtime
/// where it's built in (the package is), else candle.
pub fn default_engine() -> Backend {
    if Backend::Ort.built_in() { Backend::Ort } else { Backend::Candle }
}

/// The engine as the window names it.
pub fn engine_name(engine: Backend) -> &'static str {
    match engine {
        Backend::Ort => "ONNX Runtime",
        Backend::Candle => "candle",
    }
}

/// The engine's line in the column.
pub fn engine_line(engine: Backend) -> String {
    match engine {
        Backend::Ort => "ONNX Runtime, on the CPU".into(),
        Backend::Candle if default_engine() == Backend::Ort => "candle, on the CPU (the fallback)".into(),
        Backend::Candle => "candle, on the CPU".into(),
    }
}

fn checking_words(engine: Backend) -> String {
    format!(
        "Zyme Lite is checking that {}'s files are in place and are the ones pinned. The first time, this takes a few \
         seconds.",
        engine_name(engine)
    )
}

fn prompt_words(engine: Backend, on_disk: &OnDisk, models: &str) -> String {
    let what = match engine {
        Backend::Ort => {
            "Stable Diffusion 1.5 with the LCM LoRA fused in, exported for ONNX Runtime, TAESD's decoder and SD 1.5's \
             text encoder, from Zyme's own GitHub release"
        }
        Backend::Candle => {
            "Stable Diffusion 1.5, the LCM LoRA and TAESD, the sources' own weights, from Hugging Face at pinned \
             revisions (the slower engine, candle)"
        }
    };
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
         CreativeML Open RAIL-M, the LCM LoRA's CreativeML Open RAIL++-M and TAESD's MIT."
    )
}

fn fetching_words(engine: Backend) -> String {
    let from = match engine {
        Backend::Ort => "Zyme's GitHub release",
        Backend::Candle => "Hugging Face",
    };
    format!(
        "From {from}, each file checked against its pinned SHA-256 as it arrives. Stop keeps what came down; Download \
         takes it up again."
    )
}

fn failure_words(engine: Backend, failure: Failure, said: &str) -> (String, String) {
    let host = match engine {
        Backend::Ort => "GitHub",
        Backend::Candle => "Hugging Face",
    };
    match (failure, engine) {
        (Failure::Offline, _) => (
            "NO NETWORK".into(),
            format!(
                "Zyme Lite can't reach {host}: this machine seems to have no network. Connect it and try again; what \
                 came down is kept. ({said})"
            ),
        ),
        (Failure::Refused, Backend::Ort) => (
            "THE RELEASE CAN'T BE REACHED".into(),
            format!(
                "GitHub won't give out the release that holds the engine's files. While Zyme's repository is private, \
                 it answers only a token in {} in Zyme Lite's environment. You can use the other engine instead: \
                 candle, about three times slower, its own 4.4 GB from Hugging Face. ({said})",
                models::TOKEN_VAR
            ),
        ),
        (Failure::Refused, Backend::Candle) => {
            ("HUGGING FACE SAID NO".into(), format!("The weights can't be had from Hugging Face just now. ({said})"))
        }
        (Failure::Stopped, _) => (
            "DOWNLOAD STOPPED".into(),
            "What came down is kept: Download takes it up where it stopped, and no finished file comes down twice."
                .into(),
        ),
        (Failure::Other, _) => ("THE DOWNLOAD DIDN'T FINISH".into(), format!("{said}. Try again to take it up.")),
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

/// The words for an input folder that isn't there: nothing is drawn, and
/// no other folder is drawn from in its place ([539]).
pub fn missing_input(folder: &str) -> String {
    format!("The input folder {folder} is missing: nothing to draw from.")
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
            Job::Check(backend) => send(Event::Checked(models::check(backend, models, None))),
            Job::Fetch(backend) => {
                // A word for each file's start and every 16 MB: enough for
                // the bytes to move, not a redraw a megabyte.
                let mut said: Option<(&str, u64)> = None;
                let done = models::fetch_engine(backend, models, None, stop, |progress| {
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
/// only for another engine or, on ONNX Runtime, another thread count.
fn blend_until_stopped(
    run: &Run,
    stop: &AtomicBool,
    models: &Path,
    engine: &mut Option<Engine>,
    picker: &mut Picker,
    send: &impl Fn(Event),
) -> Result<(), Error> {
    while !stop.load(Ordering::SeqCst) {
        // Gone since Start: said, not made again empty by the draw.
        if !run.input.is_dir() {
            return Err(Error::Picture(missing_input(&run.input.display().to_string())));
        }
        let pair = picker.pair(&run.input, &run.skip)?;
        let stale = engine.as_ref().is_none_or(|loaded| {
            loaded.backend() != run.backend || (run.backend == Backend::Ort && loaded.threads() != run.threads)
        });
        if stale {
            send(Event::Loading);
            // The old one goes first, so two are never held at once.
            *engine = None;
            *engine = Some(Engine::load_with(models, PROMPT, run.backend, None, run.threads)?);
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
        let mut lite = Lite::new(Backend::Ort, 4);
        assert_eq!(lite.open(), Job::Check(Backend::Ort));
        assert!(!lite.can_start(), "not while checking");
        lite.heard(Event::Checked(Ok(OnDisk { total: 4_074_047_154, ..OnDisk::default() })));
        assert_eq!(lite.phase, Phase::Ready);
        assert!(lite.can_start());
    }

    #[test]
    fn missing_files_ask_first_with_size_place_and_licences() {
        let mut lite = Lite::new(Backend::Ort, 4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx.data"], 4_074_047_154))));
        assert!(matches!(lite.phase, Phase::Prompt(_)));
        let (heading, words) = lite.words("~/.local/share/zyme/lite/models");
        assert!(heading.contains("NEEDS"), "{heading}");
        for said in ["4.1 GB", "~/.local/share/zyme/lite/models", "network", "Open RAIL-M", "MIT", "SHA-256"] {
            assert!(words.contains(said), "{said} in {words}");
        }
        assert_eq!(lite.download(), Some(Job::Fetch(Backend::Ort)));
        assert_eq!(lite.download(), None, "one download at a time");
        assert!(!lite.can_start() && !lite.can_remove());
    }

    #[test]
    fn a_mismatched_file_is_said_and_fetched_again() {
        let mut lite = Lite::new(Backend::Ort, 4);
        let found =
            OnDisk { mismatched: vec!["unet.onnx"], to_fetch: 468_702, total: 4_074_047_154, ..OnDisk::default() };
        lite.heard(Event::Checked(Ok(found)));
        let (_, words) = lite.words("m");
        assert!(words.contains("unet.onnx is there but isn't the file pinned"), "{words}");
        assert!(words.contains("still to come"), "{words}");
    }

    #[test]
    fn a_refused_fetch_offers_the_fallback_and_only_when_asked() {
        let mut lite = Lite::new(Backend::Ort, 4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx"], 1))));
        lite.download();
        let refused =
            Error::Refused { file: "unet.onnx".into(), url: "u".into(), reason: "GitHub answered 404".into() };
        assert_eq!(lite.heard(Event::Fetched(Err(refused))), None, "never switched by itself");
        assert_eq!(lite.engine, Backend::Ort);
        assert!(lite.offers_fallback());
        let (heading, words) = lite.words("m");
        assert_eq!(heading, "THE RELEASE CAN'T BE REACHED");
        assert!(words.contains("candle") && words.contains("Hugging Face") && words.contains(models::TOKEN_VAR));
        assert_eq!(lite.primary_text(), "Try again");
        assert_eq!(lite.take_fallback(), Some(Job::Check(Backend::Candle)));
        assert_eq!((lite.engine, &lite.phase), (Backend::Candle, &Phase::Checking));
        // candle's own files are checked, and asked for with its own words.
        lite.heard(Event::Checked(Ok(on_disk(&["unet.safetensors"], 4_411_076_119))));
        assert!(lite.words("m").1.contains("Hugging Face"));
        assert_eq!(lite.download(), Some(Job::Fetch(Backend::Candle)));
        // A refusal there offers nothing further.
        let refused = Error::Refused { file: "f".into(), url: "u".into(), reason: "401".into() };
        lite.heard(Event::Fetched(Err(refused)));
        assert!(!lite.offers_fallback() && lite.take_fallback().is_none());
    }

    #[test]
    fn no_network_says_so_and_offers_no_fallback() {
        let mut lite = Lite::new(Backend::Ort, 4);
        lite.heard(Event::Checked(Ok(on_disk(&["unet.onnx"], 1))));
        lite.download();
        let offline = Error::Unreachable { file: "f".into(), url: "u".into(), reason: "Connection refused".into() };
        lite.heard(Event::Fetched(Err(offline)));
        assert_eq!(lite.words("m").0, "NO NETWORK");
        assert!(!lite.offers_fallback());
        assert_eq!(lite.download(), Some(Job::Fetch(Backend::Ort)), "Try again");
    }

    #[test]
    fn a_stopped_download_is_taken_up_again() {
        let mut lite = Lite::new(Backend::Ort, 4);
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
        let mut lite = Lite::new(Backend::Ort, 6);
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        let Some(Job::Run(run)) = lite.start("/in".into(), "/out".into(), Vec::new()) else { panic!("no run") };
        assert_eq!((run.threads, run.backend), (6, Backend::Ort));
        assert!(lite.start("/in".into(), "/out".into(), Vec::new()).is_none(), "one run at a time");
        assert!(!lite.can_remove(), "not while it runs");
        let path = "/out/blend-20261210-120000.png";
        lite.heard(Event::Made { path: path.into(), picture: RgbImage::new(1, 1), skipped: 1 });
        assert_eq!(lite.count, 1);
        assert!(
            lite.status.contains("blend-20261210-120000.png") && lite.status.contains("no picture"),
            "{}",
            lite.status
        );
        assert!(lite.stop());
        assert!(!lite.stop(), "once");
        lite.heard(Event::Ended(Ok(())));
        assert!(!lite.running && lite.can_start());
        assert_eq!(lite.status, "Stopped. 1 picture made.");
    }

    #[test]
    fn a_missing_input_folder_ends_the_run_before_any_draw() {
        let gone = std::env::temp_dir().join(format!("zyme-lite-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gone);
        let run =
            Run { backend: Backend::Candle, threads: 1, input: gone.clone(), output: "/out".into(), skip: Vec::new() };
        let ended =
            blend_until_stopped(&run, &AtomicBool::new(false), Path::new("/m"), &mut None, &mut Picker::new(), &|_| {});
        let said = ended.expect_err("nothing drawn").to_string();
        assert!(said.contains("is missing"), "{said}");
        assert!(!gone.exists(), "not made again by the draw");
    }

    #[test]
    fn fewer_than_two_pictures_ends_the_run_in_words() {
        let mut lite = Lite::new(Backend::Ort, 4);
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        lite.start("/in".into(), "/out".into(), Vec::new());
        let too_few = Error::Picture("/in has fewer than two pictures: Zyme Lite needs two to blend".into());
        lite.heard(Event::Ended(Err(too_few)));
        assert!(!lite.running);
        assert!(lite.status.contains("fewer than two pictures"), "{}", lite.status);
    }

    #[test]
    fn removing_the_models_checks_again_on_the_default_engine() {
        let mut lite = Lite::new(Backend::Candle, 4);
        lite.heard(Event::Checked(Ok(OnDisk::default())));
        assert_eq!(lite.remove(), Some(Job::Remove));
        assert_eq!(lite.heard(Event::Removed(Ok(4_100_000_000))), Some(Job::Check(default_engine())));
        assert_eq!(lite.engine, default_engine());
        assert!(lite.status.contains("4.1 GB"), "{}", lite.status);
    }

    #[test]
    fn threads_say_when_a_change_takes_effect() {
        let mut lite = Lite::new(Backend::Ort, 4);
        lite.threads = 2;
        assert!(lite.threads_note(4).contains("next Start"));
        let mut lite = Lite::new(Backend::Candle, 4);
        assert!(lite.threads_note(4).contains("next time Zyme Lite opens"));
        lite.threads = 6;
        assert!(lite.threads_note(4).contains("keeps the count it opened with (4)"));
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
