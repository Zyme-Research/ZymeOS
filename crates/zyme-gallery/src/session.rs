//! A room and what the binary does around it as its host: where the pictures
//! come from, how events and texture loads pass between the room and the
//! renderer, and, in view-only mode, where each picture hangs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gallery_core::view;
use gallery_core::{
    Event, Gallery, HangPose, HungPicture, Input, Level, Picture, PictureChange, PictureId,
    PictureSource, StateStore,
};
use gallery_render::Renderer;

/// A pile-layout seed that differs from run to run, as `Math.random` does.
pub fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |elapsed| elapsed.as_nanos() as u64)
}

/// The folder to show: the one on the command line, else `imageFolder` from
/// `gallery.config.json` in the working directory, else `images/` — the same
/// order the dev server uses.
pub fn resolve_folder(given: Option<&Path>) -> PathBuf {
    if let Some(folder) = given {
        return folder.to_path_buf();
    }
    let configured = std::fs::read_to_string("gallery.config.json")
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| {
            let folder = config.get("imageFolder")?.as_str()?.trim().to_owned();
            (!folder.is_empty()).then_some(folder)
        });
    PathBuf::from(configured.unwrap_or_else(|| "images".into()))
}

/// The host side of view-only mode: which wall slot each picture hangs in.
/// A game would bring its own layout; the binary fills the walls in order.
struct ViewHost {
    slots: Vec<(HangPose, Option<PictureId>)>,
}

impl ViewHost {
    fn new(level: &Level) -> Self {
        Self {
            slots: view::slots(level)
                .into_iter()
                .map(|pose| (pose, None))
                .collect(),
        }
    }

    /// The pose of the next free slot, now taken by `picture`.
    fn place(&mut self, picture: Picture) -> Option<HungPicture> {
        let (pose, taken) = self.slots.iter_mut().find(|(_, taken)| taken.is_none())?;
        *taken = Some(picture.id.clone());
        Some(HungPicture {
            picture,
            pose: *pose,
            scale: 1.0,
        })
    }

    fn free(&mut self, id: &PictureId) {
        for (_, taken) in &mut self.slots {
            if taken.as_ref() == Some(id) {
                *taken = None;
            }
        }
    }
}

/// A room with its picture source.
pub struct Session {
    pub gallery: Gallery,
    source: Option<Arc<dyn PictureSource>>,
    view: Option<ViewHost>,
}

impl Session {
    /// The empty room.
    pub fn empty() -> Self {
        Self {
            gallery: Gallery::empty(),
            source: None,
            view: None,
        }
    }

    /// The room for arranging: pictures in piles or where the saved state
    /// left them.
    pub fn arrange(source: Arc<dyn PictureSource>, store: Box<dyn StateStore>, seed: u64) -> Self {
        let gallery = Gallery::new(Arc::clone(&source), store, seed);
        let report = gallery.spawn_report();
        eprintln!(
            "[gallery] spawned {} canvas body(ies) ({} restored, {} hung, {} fresh, {} stale entr{} pruned)",
            gallery.canvases().len(),
            report.restored,
            report.hung,
            report.fresh,
            report.dropped.len(),
            if report.dropped.len() == 1 {
                "y"
            } else {
                "ies"
            },
        );
        Self {
            gallery,
            source: Some(source),
            view: None,
        }
    }

    /// The view-only room, with this binary as the host: every picture of the
    /// source hung in the next free wall slot.
    pub fn view_only(source: Arc<dyn PictureSource>) -> Self {
        let mut host = ViewHost::new(&Level::compile());
        let pictures = source.list().unwrap_or_default();
        let total = pictures.len();
        let hung: Vec<HungPicture> = pictures
            .into_iter()
            .filter_map(|picture| host.place(picture))
            .collect();
        eprintln!(
            "[gallery] view-only: {} of {total} picture(s) hung",
            hung.len()
        );
        Self {
            gallery: Gallery::view_only(hung),
            source: Some(source),
            view: Some(host),
        }
    }

    /// Give the renderer the picture source. Call once, before the first
    /// frame.
    pub fn attach(&self, renderer: &mut Renderer) {
        if let Some(source) = &self.source {
            renderer.set_picture_source(source);
        }
    }

    /// One frame: advance the room, then pass its events to the renderer and
    /// finished texture loads back. Returns the events.
    pub fn frame(&mut self, input: &Input, raw_dt: f32, renderer: &mut Renderer) -> Vec<Event> {
        // In view-only mode the host, not the room, follows the folder.
        if let (Some(host), Some(source)) = (self.view.as_mut(), self.source.as_ref()) {
            for change in source.poll_changes() {
                match change {
                    PictureChange::Added(picture) => {
                        if let Some(hung) = host.place(picture) {
                            self.gallery.hang(hung);
                        }
                    }
                    PictureChange::Removed(id) => {
                        host.free(&id);
                        self.gallery.take_away(&id);
                    }
                }
            }
        }
        self.gallery.frame(input, raw_dt);
        self.exchange(renderer)
    }

    /// Pass pending events to the renderer and finished loads back.
    pub fn exchange(&mut self, renderer: &mut Renderer) -> Vec<Event> {
        let events: Vec<Event> = self.gallery.drain_events().collect();
        for event in &events {
            match event {
                Event::SaveFailed(err) => eprintln!("[gallery] state save failed: {err}"),
                Event::StandingInFront(Some(id)) => eprintln!("[view] standing in front of {id}"),
                Event::StandingInFront(None) => eprintln!("[view] standing in front of nothing"),
                Event::Activated(id) => eprintln!("[view] activated {id}"),
                _ => {}
            }
        }
        renderer.apply_events(&events);
        for (key, ok) in renderer.take_finished_loads() {
            self.gallery.full_decoded(key, ok);
        }
        events
    }

    /// The room is closing: write the layout as it stands (the page-unload
    /// save).
    pub fn close(&mut self, renderer: &mut Renderer) {
        self.gallery.flush();
        self.exchange(renderer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_host_fills_slots_in_order_and_reuses_freed_ones() {
        let mut host = ViewHost::new(&Level::compile());
        assert_eq!(host.slots.len(), 324);
        let picture = |name: &str| Picture {
            id: PictureId::new(name),
            width: 100,
            height: 100,
        };
        let a = host.place(picture("a")).expect("room for a");
        let b = host.place(picture("b")).expect("room for b");
        assert_eq!(a.pose, host.slots[0].0);
        assert_eq!(b.pose, host.slots[1].0);
        host.free(&PictureId::new("a"));
        let c = host.place(picture("c")).expect("room for c");
        assert_eq!(c.pose, a.pose);
        // When the walls are full nothing more is placed.
        for i in 0..400 {
            host.place(picture(&format!("p{i}")));
        }
        assert_eq!(host.place(picture("late")), None);
    }
}
