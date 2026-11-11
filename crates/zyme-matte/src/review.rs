//! Matte's window without the window: the pictures taken in, their cut-outs
//! as they come back from the worker, which are kept, the options, and the
//! export ([227], `apps/matte.md`). Nothing is written until Export, as
//! Shotgun's firing is free.
//!
//! The worker cuts one picture after another on a thread of its own
//! ([`work`]) and keeps each one's mask at the picture's full size, so the
//! edge can be moved and every cut-out redrawn without running the model
//! again. The picture itself isn't kept: a small copy draws the grid, and
//! Export reads it again from its file, writing through `run`'s
//! [`deliver`](crate::run::deliver), as `--run` does.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;

use image::imageops::{self, FilterType};
use image::{GrayImage, Rgba, RgbaImage};
use zyme_io::{AppIo, Draw};
use zyme_matte::{FLOOR, Model, cut_at, edged};

use crate::run;

/// The longest side of a picture's small copy, which the grid shows.
pub const THUMB: u32 = 360;

/// A side of a square of the checkerboard a cut-out is shown on, in the
/// small copy's pixels.
const CHECK: u32 = 12;

/// The checkerboard's two greys: mid, so a dark subject and a light one
/// both show.
const CHECKS: [u8; 2] = [0x8a, 0x6a];

/// Where Export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Matte's output folder in `io.json` (`matte`, `~/Zyme/Matte`).
    Output,
    /// A cutout library, `~/Zyme/cutouts/<name>`.
    Library,
}

/// A picture's cut-out as the worker made it.
#[derive(Debug, Clone)]
pub struct Cutout {
    /// The mask at the picture's own size: what Export cuts with.
    pub mask: Arc<GrayImage>,
    /// Its highest value: under an edge above it, there's no subject.
    pub peak: u8,
    /// The picture, small, for the grid.
    pub thumb: RgbaImage,
    /// Its mask at the same small size.
    pub thumb_mask: GrayImage,
}

impl Cutout {
    /// The cut-out of `image` with `mask`, the same size.
    pub fn new(image: &RgbaImage, mask: GrayImage) -> Cutout {
        let (width, height) = small(image.width(), image.height());
        let thumb = imageops::resize(image, width, height, FilterType::Triangle);
        let thumb_mask = imageops::resize(&mask, width, height, FilterType::Triangle);
        let peak = mask.pixels().map(|value| value.0[0]).max().unwrap_or(0);
        Cutout { mask: Arc::new(mask), peak, thumb, thumb_mask }
    }

    /// Whether there's a subject at `edge`: something at or over it and
    /// [`FLOOR`], as a trimmed [`cut_at`] would find.
    pub fn found(&self, edge: u8) -> bool {
        self.peak >= edge.max(FLOOR)
    }

    /// The small cut-out at `edge` on a checkerboard, trimmed if `trim`:
    /// what its tile shows. `None` with no subject at that edge.
    pub fn shown(&self, trim: bool, edge: u8) -> Option<RgbaImage> {
        if !self.found(edge) {
            return None;
        }
        // A subject too small to survive the shrinking still shows, whole.
        let cut = cut_at(&self.thumb, &self.thumb_mask, trim, edge)
            .or_else(|| cut_at(&self.thumb, &self.thumb_mask, false, edge))?;
        Some(checkered(&cut))
    }
}

/// A picture `width` × `height` fitted within [`THUMB`] a side, never grown.
fn small(width: u32, height: u32) -> (u32, u32) {
    let longest = width.max(height).max(1);
    if longest <= THUMB {
        return (width.max(1), height.max(1));
    }
    let scale = |side: u32| ((u64::from(side) * u64::from(THUMB) / u64::from(longest)) as u32).max(1);
    (scale(width), scale(height))
}

/// `cut` laid over a checkerboard, so its transparent parts read as such.
fn checkered(cut: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(cut.width(), cut.height(), |x, y| {
        let ground = u32::from(CHECKS[((x / CHECK + y / CHECK) % 2) as usize]);
        let [r, g, b, a] = cut.get_pixel(x, y).0;
        let a = u32::from(a);
        let over = |c: u8| ((u32::from(c) * a + ground * (255 - a) + 127) / 255) as u8;
        Rgba([over(r), over(g), over(b), 255])
    })
}

/// Where a picture is.
#[derive(Debug, Clone)]
pub enum State {
    /// Queued, or being cut.
    Waiting,
    Cut(Cutout),
    /// It couldn't be read, or the model couldn't run.
    Failed(String),
}

/// One picture taken in.
#[derive(Debug, Clone)]
pub struct Item {
    pub path: PathBuf,
    /// Its file's name without the extension, as its cut-out is named.
    pub name: String,
    pub state: State,
    /// Kept for the export: every cut-out is, until it's clicked.
    pub kept: bool,
    /// The tile's picture at the options as they are ([`Cutout::shown`]).
    pub shown: Option<RgbaImage>,
    /// Goes up whenever the tile changes, so the window redraws only those.
    pub revision: u64,
}

/// A picture for the worker to cut: the `index`th of `batch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub batch: u64,
    pub index: usize,
    pub path: PathBuf,
}

/// What the worker says.
#[derive(Debug)]
pub enum Event {
    /// A line for the status line: the model's first download.
    Notice(String),
    /// A picture cut, or why not.
    Cut { batch: u64, index: usize, result: Result<Cutout, String> },
}

/// Reads the picture at `path` and cuts it out with `mask` (the model, or a
/// stand-in in tests).
pub fn cut_one(path: &Path, mask: impl FnOnce(&RgbaImage) -> Result<GrayImage, String>) -> Result<Cutout, String> {
    let image = run::read(path)?;
    if image.width() == 0 || image.height() == 0 {
        return Err("it's empty".to_owned());
    }
    let found = mask(&image)?;
    if found.dimensions() != image.dimensions() {
        return Err("the cutout came back at the wrong size".to_owned());
    }
    Ok(Cutout::new(&image, found))
}

/// The worker: cuts every job sent, one after another, with the model
/// loaded once (`zyme_matte::subject::matte`, its download's line sent as a
/// [`Event::Notice`]). A job from a batch that's been cleared since
/// (`current` moved on) is skipped. Runs until the window goes.
pub fn work(jobs: &Receiver<Job>, current: &AtomicU64, send: impl Fn(Event)) {
    for job in jobs {
        if job.batch != current.load(Ordering::Relaxed) {
            continue;
        }
        let result = zyme_matte::subject::matte(|line| send(Event::Notice(line.to_owned())))
            .and_then(|matte| cut_one(&job.path, |image| matte.mask(image).map_err(|e| e.to_string())));
        send(Event::Cut { batch: job.batch, index: job.index, result });
    }
}

/// An export, sent to a thread: the kept cut-outs, and how to write them.
#[derive(Debug, Clone)]
pub struct Export {
    pub folder: PathBuf,
    pub stamp: String,
    pub trim: bool,
    pub mask: bool,
    pub edge: u8,
    /// Each kept picture and its mask.
    pub kept: Vec<(PathBuf, Arc<GrayImage>)>,
}

/// What an export wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exported {
    /// Every file written, cut-outs and masks.
    pub files: Vec<PathBuf>,
    /// The cut-outs written.
    pub cutouts: usize,
    /// Why a picture couldn't be written, one line each.
    pub failed: Vec<String>,
    /// Why where they came from couldn't be recorded, if it couldn't.
    pub unrecorded: Option<String>,
}

impl Export {
    /// Reads each kept picture again, cuts it at the edge, and writes it as
    /// `--run` does ([`run::deliver`]): its name and stamp, a part-file
    /// renamed in, and its source recorded in the folder's `derived`.
    pub fn run(&self) -> Exported {
        let mut done = Exported::default();
        let model = Model::default().name();
        for (path, mask) in &self.kept {
            let name = run::source_name(path);
            let image = match run::read(path) {
                Ok(image) if image.dimensions() == mask.dimensions() => image,
                Ok(_) => {
                    done.failed.push(format!("{name} changed since it was cut"));
                    continue;
                }
                Err(e) => {
                    done.failed.push(format!("{name}: {e}"));
                    continue;
                }
            };
            let Some(cutout) = cut_at(&image, mask, self.trim, self.edge) else { continue };
            let mask = self.mask.then(|| edged(mask, self.edge));
            match run::deliver(&self.folder, path, &self.stamp, &cutout, mask.as_ref(), model) {
                Ok(delivered) => {
                    done.cutouts += 1;
                    done.files.extend(delivered.files);
                    done.unrecorded = done.unrecorded.or(delivered.unrecorded);
                }
                Err(e) => done.failed.push(e),
            }
        }
        done
    }
}

/// Everything Matte's window knows.
pub struct Review {
    pub items: Vec<Item>,
    /// The batch the grid holds: Clear moves it on, so what the worker
    /// still sends from before is dropped.
    pub batch: Arc<AtomicU64>,
    pub trim: bool,
    /// Write each cut-out's mask beside it.
    pub mask: bool,
    /// The mask's edge: under it, the alpha is dropped.
    pub edge: u8,
    pub target: Target,
    /// The cutout library's name, as typed.
    pub library: String,
    /// Its entry in `io.json`. `None` without a home folder.
    pub io: Option<AppIo>,
    draw: Draw,
    pub exporting: bool,
    pub status: String,
    revision: u64,
}

impl Review {
    pub fn new(io: Option<AppIo>) -> Review {
        Review {
            items: Vec::new(),
            batch: Arc::new(AtomicU64::new(0)),
            trim: true,
            mask: false,
            // The model's mask as it is: `--run`'s pixels.
            edge: 0,
            target: Target::Output,
            library: String::new(),
            io,
            draw: Draw::new(),
            exporting: false,
            status: String::new(),
            revision: 0,
        }
    }

    fn batch(&self) -> u64 {
        self.batch.load(Ordering::Relaxed)
    }

    /// Takes in what was opened, dropped or drawn: each picture or piece,
    /// or every one in a folder (subfolders too, every app's output and
    /// the export folder left out, as `--run` walks one). Returns what the
    /// worker should cut. A picture already in the grid isn't taken twice.
    pub fn add(&mut self, paths: &[PathBuf]) -> Vec<Job> {
        // A library not named yet leaves out the output folder instead.
        let out = self.folder().ok().or_else(|| self.io.as_ref().map(|io| io.folders().output.clone()));
        let skip = self.io.as_ref().map(|io| io.config().skipped()).unwrap_or_default();
        let mut found = Vec::new();
        let mut problems = Vec::new();
        for path in paths {
            let listed = match &out {
                Some(out) => run::inputs(path, out, &skip),
                // No home folder: nothing to leave out, so a folder that
                // can't be inside the one walked.
                None => run::inputs(path, &path.join(".zyme-matte-nowhere"), &skip),
            };
            match listed {
                Ok(listed) => found.extend(listed),
                Err(e) => problems.push(e),
            }
        }
        let batch = self.batch();
        let mut jobs = Vec::new();
        for path in found {
            if self.items.iter().any(|item| item.path == path) || jobs.iter().any(|job: &Job| job.path == path) {
                continue;
            }
            jobs.push(Job { batch, index: self.items.len(), path: path.clone() });
            self.revision += 1;
            self.items.push(Item {
                name: run::source_name(&path),
                path,
                state: State::Waiting,
                kept: true,
                shown: None,
                revision: self.revision,
            });
        }
        self.status = match (problems.first(), jobs.is_empty()) {
            (Some(problem), _) => problem.clone(),
            (None, true) if paths.len() == 1 && paths[0].is_dir() => {
                format!("No pictures in {}.", pretty(&paths[0]))
            }
            (None, true) => "Nothing new to cut.".to_owned(),
            (None, false) => self.progress(),
        };
        jobs
    }

    /// Import: a picture drawn at random from the input folder as `io.json`
    /// has it now (or `~/Zyme` if it's missing, said so), taken in.
    pub fn import(&mut self) -> Vec<Job> {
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
        let jobs = self.add(&[drawn.path]);
        if let (Some(missing), false) = (&input.missing, jobs.is_empty()) {
            self.status = format!("{} is missing: drawing from {}.", pretty(missing), pretty(&input.folder));
        }
        jobs
    }

    /// The worker's word: a cut-out lands in its tile, or a line on the
    /// status line.
    pub fn heard(&mut self, event: Event) {
        match event {
            Event::Notice(line) => self.status = line,
            Event::Cut { batch, index, result } => {
                if batch != self.batch() {
                    return;
                }
                let Some(item) = self.items.get_mut(index) else { return };
                item.state = match result {
                    Ok(cutout) => State::Cut(cutout),
                    Err(e) => {
                        eprintln!("zyme-matte: {}: {e}", item.path.display());
                        State::Failed(e)
                    }
                };
                let failed = match &item.state {
                    State::Failed(e) => Some(format!("Couldn't cut {}: {e}", item.name)),
                    _ => None,
                };
                self.redraw(index);
                self.status = failed.unwrap_or_else(|| self.progress());
            }
        }
    }

    /// How far the cutting is: "Cutting 3 of 10…", or what's there once
    /// it's done.
    pub fn progress(&self) -> String {
        let waiting = self.items.iter().filter(|item| matches!(item.state, State::Waiting)).count();
        if waiting > 0 {
            let done = self.items.len() - waiting;
            return format!("Cutting {} of {}…", done + 1, self.items.len());
        }
        let cut = self.items.iter().filter(|item| matches!(item.state, State::Cut(_))).count();
        match cut {
            0 => String::new(),
            1 => "1 cutout. Click one to leave it out of the export.".to_owned(),
            n => format!("{n} cutouts. Click one to leave it out of the export."),
        }
    }

    /// Redraws the `index`th tile at the options as they are.
    fn redraw(&mut self, index: usize) {
        let (trim, edge) = (self.trim, self.edge);
        let Some(item) = self.items.get_mut(index) else { return };
        item.shown = match &item.state {
            State::Cut(cutout) => cutout.shown(trim, edge),
            _ => None,
        };
        self.revision += 1;
        item.revision = self.revision;
    }

    fn redraw_all(&mut self) {
        for index in 0..self.items.len() {
            self.redraw(index);
        }
    }

    /// A click on a tile: a cut-out left out of the export, or back in.
    /// Only a cut-out with a subject can be.
    pub fn toggle(&mut self, index: usize) -> bool {
        let edge = self.edge;
        let Some(item) = self.items.get_mut(index) else { return false };
        if !matches!(&item.state, State::Cut(cutout) if cutout.found(edge)) {
            return false;
        }
        item.kept = !item.kept;
        self.revision += 1;
        item.revision = self.revision;
        true
    }

    /// The edge moved: every tile redrawn from its kept mask.
    pub fn set_edge(&mut self, edge: u8) -> bool {
        if edge == self.edge {
            return false;
        }
        self.edge = edge;
        self.redraw_all();
        true
    }

    pub fn set_trim(&mut self, trim: bool) -> bool {
        if trim == self.trim {
            return false;
        }
        self.trim = trim;
        self.redraw_all();
        true
    }

    /// Clear: the grid emptied, nothing written; what's still being cut is
    /// dropped.
    pub fn clear(&mut self) {
        self.batch.fetch_add(1, Ordering::Relaxed);
        self.items.clear();
        self.status = String::new();
    }

    /// The cut-outs Export would write now: kept, and with a subject at
    /// the edge.
    pub fn kept(&self) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|item| item.kept && matches!(&item.state, State::Cut(cutout) if cutout.found(self.edge)))
            .collect()
    }

    pub fn can_export(&self) -> bool {
        !self.exporting && !self.kept().is_empty()
    }

    /// The folder Export writes into: Matte's output folder as `io.json`
    /// has it now, or the cutout library named, inside `~/Zyme`.
    pub fn folder(&mut self) -> Result<PathBuf, String> {
        let io = self.io.as_mut().ok_or("No home folder to export to.")?;
        match self.target {
            Target::Output => {
                io.refresh();
                Ok(io.folders().output.clone())
            }
            Target::Library if self.library.trim().is_empty() => Err("Name the cutout library first.".to_owned()),
            Target::Library => crate::library_folder(io.config().home(), &self.library)
                .map_err(|_| "A library's name is a folder's name, not a path.".to_owned()),
        }
    }

    /// Export: what the thread needs to write the kept cut-outs, at
    /// `stamp`.
    pub fn export(&mut self, stamp: String) -> Option<Export> {
        if self.exporting {
            return None;
        }
        let kept: Vec<(PathBuf, Arc<GrayImage>)> = self
            .kept()
            .into_iter()
            .filter_map(|item| match &item.state {
                State::Cut(cutout) => Some((item.path.clone(), Arc::clone(&cutout.mask))),
                _ => None,
            })
            .collect();
        if kept.is_empty() {
            self.status = if self.items.is_empty() {
                "Open, drop or import pictures first: nothing is written until there are cutouts.".to_owned()
            } else {
                "Nothing kept to export.".to_owned()
            };
            return None;
        }
        let folder = match self.folder() {
            Ok(folder) => folder,
            Err(e) => {
                self.status = e;
                return None;
            }
        };
        self.exporting = true;
        self.status = format!("Exporting {}…", kept.len());
        Some(Export { folder, stamp, trim: self.trim, mask: self.mask, edge: self.edge, kept })
    }

    /// The export's word, on the status line.
    pub fn exported(&mut self, folder: &Path, done: &Exported) {
        self.exporting = false;
        let mut status = match done.cutouts {
            1 => format!("Exported 1 cutout to {}", pretty(folder)),
            n => format!("Exported {n} cutouts to {}", pretty(folder)),
        };
        if let Some(e) = &done.unrecorded {
            status.push_str(&format!(" (where they came from wasn't recorded: {e})"));
        }
        if let Some(first) = done.failed.first() {
            for line in &done.failed {
                eprintln!("zyme-matte: export: {line}");
            }
            status.push_str(&format!("; {} couldn't be: {first}", done.failed.len()));
        }
        self.status = status;
    }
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
