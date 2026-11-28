//! The Upscaler's window without the window ([408], `apps/upscaler.md`):
//! the pictures taken in, waiting until Upscale is clicked, the options
//! they're run at, and what the worker says back. Matte's queue on a
//! different gate: a picture taken in waits as a tile, a click takes a
//! waiting one out, and Upscale sends every waiting one to the worker, which
//! runs them one after another on a thread of its own ([`work`]) and writes
//! each result into the output folder as it's done, with its `derived`
//! record, through `run`'s [`made`](crate::run::made), as `--run` does.
//!
//! A picture taken in is read once by a second thread ([`look`]) for its
//! small copy and its size, so a big folder dropped in doesn't hold the
//! window up, and so the gate knows before the run which results will be
//! very large ([`LARGE`]): those are warned about, with their size and a
//! rough time, and the person may go on.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use zyme_io::{AppIo, Draw};
use zyme_upscaler::tile::{LARGE, result_size};
use zyme_upscaler::{Engine, Scale, Upscaler};

use crate::run;

/// The longest side of a waiting picture's small copy, which its tile shows.
pub const THUMB: u32 = 360;

/// The side of a finished tile's before/after, in the result's pixels: a
/// square from the result's middle at its own size, beside the same part
/// of the picture as it came in, enlarged without smoothing. *Why not the
/// whole result made small:* shrunk to a tile, a picture and its upscale
/// look the same; the difference is in the detail, at 1:1.
pub const DETAIL: u32 = 240;

/// The tile sizes offered: Auto ([`zyme_upscaler::default_tile`], from the
/// machine's memory) and three fixed ones.
pub const TILES: [Option<u32>; 4] = [None, Some(128), Some(256), Some(512)];

/// Rough seconds a megapixel of input takes, on each engine: the model runs
/// at 4× whatever the scale, so 2× costs what 4× does. From §6's figures
/// (a Ryzen 9 3900X at 4 threads: 1024 × 1040 in 19.7 s on ONNX Runtime,
/// 39–40 s on tract; 2048² in 52 s and 114 s), rounded up for a laptop.
const SECONDS_PER_MEGAPIXEL: [(Engine, f64); 2] = [(Engine::Ort, 20.0), (Engine::Tract, 40.0)];

/// The grey a result's transparent parts are shown over.
const GROUND: [u8; 3] = [0x7a, 0x7a, 0x7a];

/// Where a picture is.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// In the queue until Upscale; a click takes it out.
    Waiting,
    /// Sent to the worker, not yet started.
    Queued,
    /// The one the worker has in hand.
    Running,
    /// Written: its file, and the result's size.
    Done { file: PathBuf, size: (u32, u32) },
    /// It couldn't be read, upscaled or written.
    Failed(String),
}

/// One picture taken in.
#[derive(Debug, Clone)]
pub struct Item {
    /// Its own number, which the threads' word names: indices move when a
    /// waiting picture is taken out.
    pub id: u64,
    pub path: PathBuf,
    /// Its file's name without the extension, as its result is named.
    pub name: String,
    pub state: State,
    /// Its size, once [`look`] has read it.
    pub size: Option<(u32, u32)>,
    /// What its tile shows: the picture small while it waits or runs, then
    /// the before/after ([`before_after`]).
    pub shown: Option<RgbaImage>,
    /// Goes up whenever the tile changes, so the window redraws only those.
    pub revision: u64,
}

/// A picture for the looker to read: the one numbered `id` in `batch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub batch: u64,
    pub id: u64,
    pub path: PathBuf,
}

/// A picture for the worker, with what it's run at (`options.out` is the
/// folder it's written into).
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub batch: u64,
    pub id: u64,
    pub path: PathBuf,
    pub options: run::Options,
}

/// A picture upscaled and written.
#[derive(Debug, Clone)]
pub struct Finished {
    pub file: PathBuf,
    pub size: (u32, u32),
    pub preview: RgbaImage,
}

/// The engine the worker loaded, and why ONNX Runtime isn't it if it fell
/// back; or why the model couldn't be loaded.
pub type Loaded = Result<(Engine, Option<String>), String>;

/// What the threads say.
#[derive(Debug)]
pub enum Event {
    /// The model loaded (or not), at open and whenever the denoise moves.
    Engine(Loaded),
    /// A waiting picture's small copy and size, `None` if it couldn't be
    /// read (Upscale will say why).
    Looked { batch: u64, id: u64, picture: Option<(RgbaImage, (u32, u32))> },
    /// The worker took this one in hand.
    Started { batch: u64, id: u64 },
    /// A picture written, or why not.
    Done { batch: u64, id: u64, result: Result<Finished, String> },
}

/// A picture `width` × `height` fitted within `side`, never grown.
fn fitted(width: u32, height: u32, side: u32) -> (u32, u32) {
    let longest = width.max(height).max(1);
    if longest <= side {
        return (width.max(1), height.max(1));
    }
    let scale = |length: u32| ((u64::from(length) * u64::from(side) / u64::from(longest)) as u32).max(1);
    (scale(width), scale(height))
}

/// `image` over [`GROUND`], opaque.
fn flattened(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let a = u32::from(a);
        let over = |c: u8, ground: u8| ((u32::from(c) * a + u32::from(ground) * (255 - a) + 127) / 255) as u8;
        *pixel = Rgba([over(r, GROUND[0]), over(g, GROUND[1]), over(b, GROUND[2]), 255]);
    }
}

/// The small copy of `image` a waiting tile shows.
pub fn small(image: &RgbaImage) -> RgbaImage {
    let (width, height) = fitted(image.width(), image.height(), THUMB);
    let mut small = imageops::resize(image, width, height, FilterType::Triangle);
    flattened(&mut small);
    small
}

/// A finished tile's picture: a square of [`DETAIL`] (or less, for a small
/// result) from the middle of `result`, its left half the same part of
/// `source` enlarged `scale` times without smoothing (what the pixels were),
/// its right half the result (what they became), split by a line.
pub fn before_after(source: &RgbaImage, result: &RgbaImage, scale: Scale) -> RgbaImage {
    let factor = scale.factor();
    let side = DETAIL.min(result.width()).min(result.height()).max(1);
    // Aligned to whole source pixels, so the two halves show the same place.
    let left = (result.width().saturating_sub(side) / 2) / factor * factor;
    let top = (result.height().saturating_sub(side) / 2) / factor * factor;
    let mut detail = RgbaImage::from_fn(side, side, |x, y| {
        let (rx, ry) = ((left + x).min(result.width() - 1), (top + y).min(result.height() - 1));
        if x < side / 2 {
            let (sx, sy) = ((rx / factor).min(source.width() - 1), (ry / factor).min(source.height() - 1));
            *source.get_pixel(sx, sy)
        } else {
            *result.get_pixel(rx, ry)
        }
    });
    flattened(&mut detail);
    for y in 0..side {
        detail.put_pixel(side / 2, y, Rgba([0xe9, 0xe9, 0xe3, 255]));
    }
    detail
}

/// The size of the picture at `path` without reading all of it, where its
/// format allows (a raster's header); `None` for a `.zyme` piece.
fn dimensions(path: &Path) -> Option<(u32, u32)> {
    if zyme_io::is_piece(path) {
        return None;
    }
    image::image_dimensions(path).ok()
}

/// Rough seconds `engine` takes on a `width` × `height` picture.
pub fn estimate(width: u32, height: u32, engine: Engine) -> u64 {
    let per = SECONDS_PER_MEGAPIXEL.iter().find(|(e, _)| *e == engine).map_or(40.0, |(_, per)| *per);
    let megapixels = f64::from(width) * f64::from(height) / 1e6;
    (megapixels * per).ceil() as u64
}

/// `seconds` as a rough time: "about 40 s", "about 3 min", "about 1 h 20 min".
pub fn rough(seconds: u64) -> String {
    match seconds {
        0..90 => format!("about {} s", seconds.div_ceil(10).max(1) * 10),
        90..5400 => format!("about {} min", seconds.div_ceil(60)),
        _ => {
            let minutes = seconds.div_ceil(60);
            format!("about {} h {} min", minutes / 60, minutes % 60)
        }
    }
}

/// The looker: reads each picture taken in and sends its small copy and
/// size. A job from a batch that's been cleared since is skipped. Runs
/// until the window goes.
pub fn look(looks: &Receiver<Look>, current: &AtomicU64, send: impl Fn(Event)) {
    for job in looks {
        if job.batch != current.load(Ordering::Relaxed) {
            continue;
        }
        let picture = run::read(&job.path).ok().map(|image| (small(&image), image.dimensions()));
        send(Event::Looked { batch: job.batch, id: job.id, picture });
    }
}

/// One job: the picture read, upscaled, written with its record, and its
/// before/after made.
pub fn process(upscaler: &Upscaler, job: &Job) -> Result<Finished, String> {
    let image = run::read(&job.path)?;
    if image.width() == 0 || image.height() == 0 {
        return Err("it's empty".to_owned());
    }
    let out = job.options.out.as_deref().ok_or("nowhere to write it")?;
    let (file, result) = run::made(upscaler, &image, &job.path, out, &job.options, &zyme_io::stamp_now())?;
    let preview = before_after(&image, &result, job.options.scale);
    Ok(Finished { file, size: result.dimensions(), preview })
}

/// The worker: loads the model at `denoise` first, so the window can name
/// the engine before any run, then upscales every job sent, one after
/// another, loading the model again only when a job's denoise differs
/// (`open`: [`Upscaler::open`], or a stand-in in tests). A job from a batch
/// that's been cleared since is skipped; a picture that fails is reported
/// and the next one goes on. Runs until the window goes.
pub fn work(
    jobs: &Receiver<Job>,
    current: &AtomicU64,
    denoise: f32,
    open: impl Fn(f32) -> Result<Upscaler, String>,
    send: impl Fn(Event),
) {
    let load = |denoise: f32| {
        let opened = open(denoise);
        send(Event::Engine(match &opened {
            Ok(upscaler) => Ok((upscaler.engine(), upscaler.fell_back().map(str::to_owned))),
            Err(e) => Err(e.clone()),
        }));
        opened
    };
    let mut loaded = (denoise, load(denoise));
    for job in jobs {
        if job.batch != current.load(Ordering::Relaxed) {
            continue;
        }
        if loaded.0 != job.options.denoise || loaded.1.is_err() {
            loaded = (job.options.denoise, load(job.options.denoise));
        }
        send(Event::Started { batch: job.batch, id: job.id });
        let result = match &loaded.1 {
            Ok(upscaler) => process(upscaler, &job),
            Err(e) => Err(e.clone()),
        };
        send(Event::Done { batch: job.batch, id: job.id, result });
    }
}

/// Everything the Upscaler's window knows.
pub struct Queue {
    pub items: Vec<Item>,
    /// The batch the grid holds: Clear moves it on, so what the looker
    /// still sends from before is dropped.
    pub batch: Arc<AtomicU64>,
    pub scale: Scale,
    /// 0 keeps the noise, 1 removes the most.
    pub denoise: f32,
    /// `None`: Auto.
    pub tile: Option<u32>,
    /// Its entry in `io.json`. `None` without a home folder.
    pub io: Option<AppIo>,
    draw: Draw,
    /// The engine the worker has loaded, once it has.
    pub engine: Option<Loaded>,
    /// The large results Upscale would make, said before the run; the
    /// person goes on or doesn't.
    pub warning: Option<String>,
    pub status: String,
    revision: u64,
    /// The number the next picture taken in gets.
    next: u64,
    /// How many pictures the Upscales under way sent: what "Upscaling 3 of
    /// 10" counts to. Back to 0 once nothing runs.
    run: usize,
}

impl Queue {
    pub fn new(io: Option<AppIo>) -> Queue {
        let defaults = zyme_upscaler::Options::default();
        Queue {
            items: Vec::new(),
            batch: Arc::new(AtomicU64::new(0)),
            scale: Scale::default(),
            denoise: defaults.denoise,
            tile: None,
            io,
            draw: Draw::new(),
            engine: None,
            warning: None,
            status: String::new(),
            revision: 0,
            next: 0,
            run: 0,
        }
    }

    fn batch(&self) -> u64 {
        self.batch.load(Ordering::Relaxed)
    }

    /// The folder results are written into: the Upscaler's output as
    /// `io.json` has it now.
    pub fn folder(&mut self) -> Result<PathBuf, String> {
        let io = self.io.as_mut().ok_or("No home folder to write into.")?;
        io.refresh();
        Ok(io.export_folder())
    }

    /// Takes in what was opened, dropped or drawn: each picture or piece, or
    /// every one in a folder (subfolders too, every app's output and the
    /// Upscaler's own left out, as `--run` walks one). Each waits, until
    /// Upscale; what's returned is for [`look`]. A picture already in the
    /// grid isn't taken twice.
    pub fn add(&mut self, paths: &[PathBuf]) -> Vec<Look> {
        let out = self.io.as_ref().map(AppIo::export_folder);
        let skip = self.io.as_ref().map(|io| io.config().skipped()).unwrap_or_default();
        let mut found = Vec::new();
        let mut problems = Vec::new();
        for path in paths {
            // No home folder: nothing to leave out, so a folder that can't
            // be inside the one walked.
            let out = out.clone().unwrap_or_else(|| path.join(".zyme-upscaler-nowhere"));
            match run::inputs(path, &out, &skip) {
                Ok(listed) => found.extend(listed),
                Err(e) => problems.push(e),
            }
        }
        let batch = self.batch();
        let mut looks = Vec::new();
        for path in found {
            if self.items.iter().any(|item| item.path == path) || looks.iter().any(|look: &Look| look.path == path) {
                continue;
            }
            let id = self.next;
            self.next += 1;
            looks.push(Look { batch, id, path: path.clone() });
            self.revision += 1;
            self.items.push(Item {
                id,
                name: run::source_name(&path),
                path,
                state: State::Waiting,
                size: None,
                shown: None,
                revision: self.revision,
            });
        }
        self.status = match (problems.first(), looks.is_empty()) {
            (Some(problem), _) => problem.clone(),
            (None, true) if paths.len() == 1 && paths[0].is_dir() => format!("No pictures in {}.", pretty(&paths[0])),
            (None, true) => "Nothing new to take in.".to_owned(),
            (None, false) => self.progress(),
        };
        looks
    }

    /// Import: a picture drawn at random from the input folder as `io.json`
    /// has it now (or `~/Zyme` if it's missing, said so), taken in.
    pub fn import(&mut self) -> Vec<Look> {
        let Some(io) = &mut self.io else {
            self.status = "No home folder to draw from.".to_owned();
            return Vec::new();
        };
        io.refresh();
        let Some(input) = io.input() else {
            self.status = "No input folder.".to_owned();
            return Vec::new();
        };
        let drawn = match self.draw.draw(&input.folder, &io.config().skipped()) {
            Ok(drawn) => drawn,
            Err(e) => {
                self.status = format!("Can't read {}: {e}", pretty(&input.folder));
                return Vec::new();
            }
        };
        let Some(drawn) = drawn else {
            self.status = match &input.missing {
                Some(missing) => {
                    format!(
                        "Nothing to import: {} is missing, and {} is empty.",
                        pretty(missing),
                        pretty(&input.folder)
                    )
                }
                None => format!("Nothing to import: put pictures in {}.", pretty(&input.folder)),
            };
            return Vec::new();
        };
        let looks = self.add(&[drawn.path]);
        if let (Some(missing), false) = (&input.missing, looks.is_empty()) {
            self.status = format!("{} is missing: drawing from {}.", pretty(missing), pretty(&input.folder));
        }
        looks
    }

    /// The index of the picture numbered `id` in `batch`, if it's still in
    /// the grid.
    fn find(&self, batch: u64, id: u64) -> Option<usize> {
        if batch != self.batch() {
            return None;
        }
        self.items.iter().position(|item| item.id == id)
    }

    fn touch(&mut self, index: usize) {
        self.revision += 1;
        self.items[index].revision = self.revision;
    }

    /// The threads' word.
    pub fn heard(&mut self, event: Event) {
        match event {
            Event::Engine(loaded) => {
                if let Err(e) = &loaded {
                    eprintln!("zyme-upscaler: {e}");
                }
                self.engine = Some(loaded);
            }
            Event::Looked { batch, id, picture } => {
                let Some(index) = self.find(batch, id) else { return };
                let item = &mut self.items[index];
                if let Some((small, size)) = picture {
                    item.size = Some(size);
                    if !matches!(item.state, State::Done { .. }) {
                        item.shown = Some(small);
                    }
                }
                self.touch(index);
            }
            Event::Started { batch, id } => {
                let Some(index) = self.find(batch, id) else { return };
                self.items[index].state = State::Running;
                self.touch(index);
                self.status = self.progress();
            }
            Event::Done { batch, id, result } => {
                let Some(index) = self.find(batch, id) else { return };
                let item = &mut self.items[index];
                let failed = match result {
                    Ok(done) => {
                        item.state = State::Done { file: done.file, size: done.size };
                        item.shown = Some(done.preview);
                        None
                    }
                    Err(e) => {
                        eprintln!("zyme-upscaler: {}: {e}", item.path.display());
                        let line = format!("Couldn't upscale {}: {e}", item.name);
                        item.state = State::Failed(e);
                        Some(line)
                    }
                };
                self.touch(index);
                if self.busy() == 0 {
                    self.run = 0;
                }
                self.status = failed.unwrap_or_else(|| self.progress());
            }
        }
    }

    /// How many pictures wait for Upscale.
    pub fn waiting(&self) -> usize {
        self.items.iter().filter(|item| item.state == State::Waiting).count()
    }

    /// How many are with the worker, in hand or queued.
    pub fn busy(&self) -> usize {
        self.items.iter().filter(|item| matches!(item.state, State::Queued | State::Running)).count()
    }

    /// How far the run is: "Upscaling 3 of 10…", or what's done once it's
    /// over, and how many wait for the next Upscale.
    pub fn progress(&self) -> String {
        let waiting = self.waiting();
        let busy = self.busy();
        let then = match waiting {
            0 => String::new(),
            1 => " 1 waits for Upscale.".to_owned(),
            n => format!(" {n} wait for Upscale."),
        };
        if busy > 0 {
            let run = self.run.max(busy);
            return format!("Upscaling {} of {run}…{then}", run - busy + 1);
        }
        let done = self.items.iter().filter(|item| matches!(item.state, State::Done { .. })).count();
        let failed = self.items.iter().filter(|item| matches!(item.state, State::Failed(_))).count();
        let failed = match failed {
            0 => String::new(),
            n => format!(", {n} couldn't be"),
        };
        match (done, waiting) {
            (0, 0) if failed.is_empty() => String::new(),
            (0, 1) => "1 waiting. Click it to take it out, or Upscale.".to_owned(),
            (0, n) if n > 1 => format!("{n} waiting. Click one to take it out, or Upscale them."),
            (1, _) => format!("1 upscaled{failed}.{then}"),
            (n, _) => format!("{n} upscaled{failed}.{then}"),
        }
    }

    /// Whether Upscale has anything to do.
    pub fn can_upscale(&self) -> bool {
        self.waiting() > 0 && self.warning.is_none()
    }

    /// The engine whose speed the rough time is from: the loaded one, or
    /// ONNX Runtime's until it's known.
    fn engine_for_estimate(&self) -> Engine {
        match &self.engine {
            Some(Ok((engine, _))) => *engine,
            _ => Engine::Ort,
        }
    }

    /// The waiting pictures whose result would be over [`LARGE`] on a side
    /// at the scale chosen: each one's name, the result's size and a rough
    /// time.
    pub fn large(&self) -> Vec<(String, (u32, u32), u64)> {
        let engine = self.engine_for_estimate();
        self.items
            .iter()
            .filter(|item| item.state == State::Waiting)
            .filter_map(|item| {
                let (width, height) = item.size.or_else(|| dimensions(&item.path))?;
                let result = result_size(width, height, self.scale);
                (result.0 > LARGE || result.1 > LARGE)
                    .then(|| (item.name.clone(), result, estimate(width, height, engine)))
            })
            .collect()
    }

    /// Upscale: every waiting picture sent to the worker, in the grid's
    /// order, at the options as they are. If any result would be very
    /// large, nothing is sent yet: the [`warning`](Queue::warning) says
    /// which, how big and how long, and [`go_on`](Queue::go_on) sends them.
    pub fn upscale(&mut self) -> Vec<Job> {
        if self.waiting() == 0 || self.warning.is_some() {
            return Vec::new();
        }
        let large = self.large();
        if large.is_empty() {
            return self.send();
        }
        let named: Vec<String> = large
            .iter()
            .take(3)
            .map(|(name, (width, height), seconds)| format!("{name} becomes {width} × {height} ({})", rough(*seconds)))
            .collect();
        let more = match large.len() {
            0..=3 => String::new(),
            n => format!(", and {} more", n - 3),
        };
        let (them, it) = if large.len() == 1 { ("result", "It") } else { ("results", "Each") };
        self.warning = Some(format!(
            "Very large {them}, over {LARGE} px on a side: {}{more}. {it} takes a while and much memory to write; \
             the rest of the queue waits behind it.",
            named.join("; ")
        ));
        self.status = "Upscale anyway, or take the large ones out first.".to_owned();
        Vec::new()
    }

    /// The warning answered yes: the queue sent as it is.
    pub fn go_on(&mut self) -> Vec<Job> {
        if self.warning.take().is_none() {
            return Vec::new();
        }
        self.send()
    }

    /// The warning answered no: nothing sent, the queue as it was.
    pub fn not_now(&mut self) {
        if self.warning.take().is_some() {
            self.status = self.progress();
        }
    }

    fn send(&mut self) -> Vec<Job> {
        let folder = match self.folder() {
            Ok(folder) => folder,
            Err(e) => {
                self.status = e;
                return Vec::new();
            }
        };
        let batch = self.batch();
        let mut jobs = Vec::new();
        for index in 0..self.items.len() {
            if self.items[index].state != State::Waiting {
                continue;
            }
            let item = &mut self.items[index];
            item.state = State::Queued;
            let options = run::Options {
                out: Some(folder.clone()),
                scale: self.scale,
                denoise: self.denoise,
                tile: self.tile,
                ..run::Options::new(item.path.clone())
            };
            jobs.push(Job { batch, id: item.id, path: item.path.clone(), options });
            self.touch(index);
        }
        self.run += jobs.len();
        self.status = self.progress();
        jobs
    }

    /// A waiting picture taken out of the queue. Only a waiting one can be:
    /// one queued, running or done stays. Its warning, if one was up, is
    /// looked at again on the next Upscale.
    pub fn remove(&mut self, index: usize) -> bool {
        if self.items.get(index).is_none_or(|item| item.state != State::Waiting) {
            return false;
        }
        self.items.remove(index);
        self.warning = None;
        self.status = self.progress();
        true
    }

    /// The file written for the picture at `index`, if it's done: what its
    /// tile's right-click menu is for. A waiting, queued, running or failed
    /// one has none.
    pub fn result(&self, index: usize) -> Option<&Path> {
        match &self.items.get(index)?.state {
            State::Done { file, .. } => Some(file),
            _ => None,
        }
    }

    /// Show in output folder ([418]): `start` is handed the result of the
    /// picture at `index`, which Files opens on with it selected (`zyme-files
    /// <file>`). A result moved or deleted since is gone from its folder, so
    /// the folder is handed over instead and the status line says why the
    /// result isn't selected. Where Files can't be started, the status line
    /// says so; nothing else changes. `start` stands in for the program in
    /// the tests.
    pub fn show_in_folder(&mut self, index: usize, start: impl FnOnce(&Path) -> std::io::Result<()>) {
        let Some(file) = self.result(index).map(Path::to_owned) else { return };
        let (target, gone) = match file.parent() {
            Some(folder) if !file.exists() && folder.is_dir() => (folder.to_owned(), true),
            _ => (file.clone(), false),
        };
        match start(&target) {
            Err(e) => self.status = format!("Couldn't start Files to show {}: {e}", file_name(&file)),
            Ok(()) if gone => {
                self.status = format!("{} isn't in {} any more.", file_name(&file), pretty(&target));
            }
            Ok(()) => {}
        }
    }

    /// Whether Clear can empty the grid: not while a run is under way.
    pub fn can_clear(&self) -> bool {
        !self.items.is_empty() && self.busy() == 0
    }

    /// Clear: the grid emptied; nothing written is touched.
    pub fn clear(&mut self) {
        if !self.can_clear() {
            return;
        }
        self.batch.fetch_add(1, Ordering::Relaxed);
        self.items.clear();
        self.warning = None;
        self.run = 0;
        self.status = String::new();
    }

    /// The engine as the status line names it.
    pub fn engine_line(&self) -> String {
        match &self.engine {
            None => "loading the model…".to_owned(),
            Some(Ok((Engine::Ort, _))) => "on ONNX Runtime".to_owned(),
            Some(Ok((Engine::Tract, Some(_)))) => "on tract (slower)".to_owned(),
            Some(Ok((Engine::Tract, None))) => "on tract".to_owned(),
            Some(Err(_)) => "the model couldn't load".to_owned(),
        }
    }

    /// The engine said in full, under ENGINE: why it's tract, if it fell
    /// back, or why the model couldn't load.
    pub fn engine_note(&self) -> String {
        match &self.engine {
            None => "The model is loading.".to_owned(),
            Some(Ok((Engine::Ort, _))) => "ONNX Runtime, the suite's shared copy (zyme-onnxruntime).".to_owned(),
            Some(Ok((Engine::Tract, Some(why)))) => {
                format!("tract, not ONNX Runtime: slower, the same pictures. {why}")
            }
            Some(Ok((Engine::Tract, None))) => "tract.".to_owned(),
            Some(Err(e)) => e.clone(),
        }
    }
}

/// A file's own name, as said in the status line.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// A path as shown: the home folder as `~`.
pub fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests;
