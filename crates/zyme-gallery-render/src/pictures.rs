//! Picture textures: thumbnails for every canvas and full-tier textures for
//! the ones `gallery-core` asks for. Fetching, decoding and mipmapping run on
//! worker threads; only the upload touches the GPU, on the caller's thread.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;

use gallery_core::{CanvasKey, Event, PictureId, PictureSource, Tier};

use crate::textures::{self, GpuTexture, Pixels};

/// Longest edge of the always-resident thumbnail, pixels.
pub const THUMB_EDGE: u32 = 256;
/// Longest edge of the streamed full tier, pixels.
pub const FULL_EDGE: u32 = 1024;
/// Thumbnail decodes in flight at startup, in folder order.
pub const STARTUP_CONCURRENCY: usize = 5;
/// Full-tier decode threads; `gallery-core` never asks for more at once.
pub const FULL_WORKERS: usize = gallery_core::lod::MAX_IN_FLIGHT;

/// Longest-edge cap of a tier.
pub fn tier_edge(tier: Tier) -> u32 {
    match tier {
        Tier::Thumb => THUMB_EDGE,
        Tier::Full => FULL_EDGE,
    }
}

struct Job {
    key: CanvasKey,
    id: PictureId,
    tier: Tier,
}

struct Decoded {
    key: CanvasKey,
    tier: Tier,
    chain: Result<Vec<Pixels>, String>,
}

/// A texture bound for the unlit pipeline.
pub(crate) struct Bound {
    pub bind: wgpu::BindGroup,
    bytes: u64,
    _texture: GpuTexture,
}

#[derive(Default)]
struct Entry {
    thumb: Option<Bound>,
    /// Decoded full tier waiting for its upload.
    full_pixels: Option<Vec<Pixels>>,
    full: Option<Bound>,
}

/// Fetch, decode, cap to the tier's edge and build the mip chain.
fn decode(source: &dyn PictureSource, id: &PictureId, tier: Tier) -> Result<Vec<Pixels>, String> {
    let bytes = source.bytes(id, tier).map_err(|err| err.to_string())?;
    let mut pixels = Pixels::decode(&bytes).map_err(|err| err.to_string())?;
    let edge = tier_edge(tier);
    let longest = pixels.width.max(pixels.height);
    if longest > edge {
        // A source that hands back more than the tier asks for is capped here,
        // so the texture budget holds whatever the source does.
        let scale = edge as f32 / longest as f32;
        let width = ((pixels.width as f32 * scale).round() as u32).max(1);
        let height = ((pixels.height as f32 * scale).round() as u32).max(1);
        let image = image::RgbaImage::from_raw(pixels.width, pixels.height, pixels.rgba)
            .ok_or("decoded picture has the wrong length")?;
        let resized =
            image::imageops::resize(&image, width, height, image::imageops::FilterType::Lanczos3);
        pixels = Pixels {
            width,
            height,
            rgba: resized.into_raw(),
        };
    }
    Ok(textures::mip_chain(pixels, true))
}

fn spawn_workers(
    count: usize,
    name: &str,
    source: &Arc<dyn PictureSource>,
    results: &Sender<Decoded>,
) -> Sender<Job> {
    let (jobs, queue) = channel::<Job>();
    let queue = Arc::new(Mutex::new(queue));
    for index in 0..count {
        let queue = Arc::clone(&queue);
        let source = Arc::clone(source);
        let results = results.clone();
        let spawned = thread::Builder::new()
            .name(format!("{name}-{index}"))
            .spawn(move || {
                loop {
                    // Hold the lock only to take one job, first come first served.
                    let job = match queue.lock() {
                        Ok(queue) => queue.recv(),
                        Err(_) => return,
                    };
                    let Ok(job) = job else {
                        return; // The renderer is gone.
                    };
                    let chain = decode(source.as_ref(), &job.id, job.tier);
                    let done = Decoded {
                        key: job.key,
                        tier: job.tier,
                        chain,
                    };
                    if results.send(done).is_err() {
                        return;
                    }
                }
            });
        if let Err(err) = spawned {
            log::error!("could not start picture worker {name}-{index}: {err}");
        }
    }
    jobs
}

/// Every picture texture and the workers that produce them.
pub(crate) struct Pictures {
    thumb_jobs: Sender<Job>,
    full_jobs: Sender<Job>,
    results: Receiver<Decoded>,
    ids: HashMap<CanvasKey, PictureId>,
    entries: HashMap<CanvasKey, Entry>,
    finished_full: Vec<(CanvasKey, bool)>,
    bytes: u64,
}

impl Pictures {
    pub fn new(source: &Arc<dyn PictureSource>) -> Self {
        let (results_tx, results) = channel();
        Self {
            thumb_jobs: spawn_workers(STARTUP_CONCURRENCY, "thumb", source, &results_tx),
            full_jobs: spawn_workers(FULL_WORKERS, "full", source, &results_tx),
            results,
            ids: HashMap::new(),
            entries: HashMap::new(),
            finished_full: Vec::new(),
            bytes: 0,
        }
    }

    /// Bytes of GPU texture memory held by pictures.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Number of thumbnails and full textures on the GPU.
    pub fn counts(&self) -> (usize, usize) {
        let thumbs = self.entries.values().filter(|e| e.thumb.is_some()).count();
        let fulls = self.entries.values().filter(|e| e.full.is_some()).count();
        (thumbs, fulls)
    }

    /// The texture a canvas front is drawn with, if any has arrived.
    pub fn front(&self, key: CanvasKey, tier: Tier) -> Option<&wgpu::BindGroup> {
        let entry = self.entries.get(&key)?;
        let full = if tier == Tier::Full {
            entry.full.as_ref()
        } else {
            None
        };
        full.or(entry.thumb.as_ref()).map(|bound| &bound.bind)
    }

    fn free(bytes: &mut u64, slot: &mut Option<Bound>) {
        if let Some(bound) = slot.take() {
            *bytes -= bound.bytes;
        }
    }

    /// React to one event from `gallery-core`.
    pub fn apply(
        &mut self,
        event: &Event,
        upload: &mut dyn FnMut(&str, &[Pixels]) -> Option<Bound>,
    ) {
        match event {
            Event::PictureAdded { key, picture } => {
                self.ids.insert(*key, picture.id.clone());
                self.entries.insert(*key, Entry::default());
                let job = Job {
                    key: *key,
                    id: picture.id.clone(),
                    tier: Tier::Thumb,
                };
                if self.thumb_jobs.send(job).is_err() {
                    log::error!("thumbnail workers are gone");
                }
            }
            Event::PictureRemoved { key, .. } => {
                self.ids.remove(key);
                if let Some(mut entry) = self.entries.remove(key) {
                    Self::free(&mut self.bytes, &mut entry.thumb);
                    Self::free(&mut self.bytes, &mut entry.full);
                }
            }
            Event::LoadFull(key) => match self.ids.get(key) {
                Some(id) => {
                    let job = Job {
                        key: *key,
                        id: id.clone(),
                        tier: Tier::Full,
                    };
                    if self.full_jobs.send(job).is_err() {
                        self.finished_full.push((*key, false));
                    }
                }
                None => self.finished_full.push((*key, false)),
            },
            Event::UploadFull(key) => {
                if let Some(entry) = self.entries.get_mut(key)
                    && let Some(chain) = entry.full_pixels.take()
                {
                    Self::free(&mut self.bytes, &mut entry.full);
                    entry.full = upload("picture full", &chain);
                    self.bytes += entry.full.as_ref().map_or(0, |b| b.bytes);
                }
            }
            Event::FreeFull(key) => {
                if let Some(entry) = self.entries.get_mut(key) {
                    entry.full_pixels = None;
                    Self::free(&mut self.bytes, &mut entry.full);
                }
            }
            Event::LayoutChanged
            | Event::SaveFailed(_)
            | Event::StandingInFront(_)
            | Event::Activated(_) => {}
        }
    }

    /// Take finished decodes off the workers. Thumbnails are uploaded at once;
    /// full-tier pixels wait for `gallery-core` to budget their upload.
    pub fn receive(&mut self, upload: &mut dyn FnMut(&str, &[Pixels]) -> Option<Bound>) {
        while let Ok(done) = self.results.try_recv() {
            let entry = self.entries.get_mut(&done.key);
            match (done.tier, done.chain, entry) {
                (Tier::Thumb, Ok(chain), Some(entry)) => {
                    Self::free(&mut self.bytes, &mut entry.thumb);
                    entry.thumb = upload("picture thumb", &chain);
                    self.bytes += entry.thumb.as_ref().map_or(0, |b| b.bytes);
                }
                (Tier::Full, Ok(chain), Some(entry)) => {
                    entry.full_pixels = Some(chain);
                    self.finished_full.push((done.key, true));
                }
                (Tier::Full, Ok(_), None) => self.finished_full.push((done.key, true)),
                (tier, Err(err), _) => {
                    let name = self.ids.get(&done.key).map_or("?", |id| id.as_str());
                    log::warn!("skipping {tier:?} of {name:?}: {err}");
                    if tier == Tier::Full {
                        self.finished_full.push((done.key, false));
                    }
                }
                // A thumbnail for a canvas that has since been removed.
                (Tier::Thumb, Ok(_), None) => {}
            }
        }
    }

    /// Full-tier loads that finished since the last call: `(key, ok)`.
    pub fn take_finished(&mut self) -> std::vec::Drain<'_, (CanvasKey, bool)> {
        self.finished_full.drain(..)
    }
}

impl Bound {
    pub fn new(bind: wgpu::BindGroup, texture: GpuTexture) -> Self {
        Self {
            bind,
            bytes: texture.bytes,
            _texture: texture,
        }
    }
}
