//! The frame loop, ported from `src/main.js`: a fixed-timestep accumulator
//! with render interpolation, driving the player, the grab controller and the
//! physics world, and reconciling the room with its picture source.

use std::sync::Arc;

use glam::{Quat, Vec3};

use crate::canvas::Canvas;
use crate::grab::Grab;
use crate::input::Input;
use crate::level::{Level, Space};
use crate::lod::Lod;
use crate::physics::{FIXED_DT, Physics};
use crate::piles;
use crate::player::{Player, SPAWN};
use crate::rng::Rng;
use crate::scene::{Camera, CanvasInstance, CanvasKey, Event, FrameStats, Hint, Scene};
use crate::source::{Picture, PictureChange, PictureId, PictureSource, StateStore};
use crate::state::{self, Debounce, SavedSpaces, SavedState};
use crate::view::{self, HungPicture};

/// Anti-teleport clamp on one frame's delta, seconds.
pub const MAX_DT: f32 = 1.0 / 8.0;
/// Hard cap on sub-steps per frame so a stall cannot spiral.
pub const MAX_SUBSTEPS: u32 = 5;
/// Seconds between checks for the piles having come to rest. The check only
/// feeds a debounced save, so per-frame resolution buys nothing.
pub const SETTLE_SCAN_INTERVAL: f32 = 0.2;
/// Minimum seconds between settle-triggered saves. A settle inside the
/// cooldown is remembered, not dropped.
pub const SETTLE_SAVE_COOLDOWN: f32 = 5.0;

/// What the room is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Pictures can be picked up, carried, hung, taken down and resized.
    Arrange,
    /// Pictures hang where the host put them; the player looks and clicks.
    ViewOnly,
}

/// What the saved state and the folder amounted to at startup.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpawnReport {
    /// Canvases restored at their saved pose.
    pub restored: usize,
    /// Of those, how many are hung.
    pub hung: usize,
    /// Pictures with no saved pose, dropped into piles.
    pub fresh: usize,
    /// Saved entries whose pictures are gone.
    pub dropped: Vec<String>,
}

/// The room and everything in it.
pub struct Gallery {
    level: Level,
    /// The saved hangings of the spaces not shown ([532]), kept to be
    /// written back beside the shown one's and restored on a switch.
    elsewhere: SavedSpaces,
    physics: Physics,
    player: Player,
    mode: Mode,
    /// View-only: the picture the player is standing in front of.
    standing: Option<CanvasKey>,
    source: Option<Arc<dyn PictureSource>>,
    store: Option<Box<dyn StateStore>>,
    debounce: Debounce,
    settle_accum: f32,
    settle_cooldown: f32,
    settle_pending: bool,
    settle_was_active: bool,
    report: SpawnReport,
    canvases: Vec<Canvas>,
    next_key: u32,
    grab: Grab,
    lod: Lod,
    rng: Rng,
    accumulator: f32,
    /// The camera the last frame was rendered from. Clicks and the hint
    /// resolve against this, i.e. against what is on screen.
    camera: Camera,
    instances: Vec<CanvasInstance>,
    events: Vec<Event>,
    hint: Option<Hint>,
    stats: FrameStats,
}

impl Gallery {
    /// An empty room.
    pub fn empty() -> Self {
        Self::empty_in(Space::Room)
    }

    /// An empty space.
    pub fn empty_in(space: Space) -> Self {
        let level = Level::of(space);
        let mut physics = Physics::new(&level);
        let player = spawn_player(&level, &mut physics);
        let camera = Camera {
            position: player.eye(&physics),
            rotation: player.rotation(),
        };
        Self {
            level,
            elsewhere: SavedSpaces::default(),
            physics,
            player,
            mode: Mode::Arrange,
            standing: None,
            source: None,
            store: None,
            debounce: Debounce::default(),
            // Seeded off the phase the texture streamer ticks on, so the two
            // periodic checks interleave instead of landing on one frame.
            settle_accum: SETTLE_SCAN_INTERVAL * 0.4,
            settle_cooldown: 0.0,
            settle_pending: false,
            settle_was_active: false,
            report: SpawnReport::default(),
            canvases: Vec::new(),
            next_key: 0,
            grab: Grab::new(),
            lod: Lod::new(),
            rng: Rng::new(0),
            accumulator: 0.0,
            camera,
            instances: Vec::new(),
            events: Vec::new(),
            hint: None,
            stats: FrameStats::default(),
        }
    }

    /// A room holding the pictures of `source`, reconciled against the state
    /// in `store`: a picture with a saved pose is restored exactly (hung ones
    /// fixed to the wall, loose ones at rest where they lay), a picture
    /// without one drops into a disorganised pile in the spawn room, and a
    /// saved entry whose picture is gone spawns nothing. `seed` fixes the pile
    /// layout. Pictures added to or removed from the source while the room
    /// runs appear and disappear, and every change is saved back to `store`.
    ///
    /// The room opens in the space it was last saved in ([532]).
    pub fn new(source: Arc<dyn PictureSource>, store: Box<dyn StateStore>, seed: u64) -> Self {
        Self::new_in(source, store, seed, None)
    }

    /// [`Gallery::new`], in `space` if one is given rather than the space
    /// last saved.
    pub fn new_in(
        source: Arc<dyn PictureSource>,
        mut store: Box<dyn StateStore>,
        seed: u64,
        space: Option<Space>,
    ) -> Self {
        // A store with nothing readable starts fresh.
        let mut saved = store
            .load()
            .map(|json| SavedSpaces::parse(&json))
            .unwrap_or_default();
        let space = space.unwrap_or(saved.space);
        let mut gallery = Self::empty_in(space);
        gallery.rng = Rng::new(seed);
        // A source that cannot list starts an empty room; the watch may still
        // deliver pictures later.
        let pictures = source.list().unwrap_or_default();
        let shown = saved.take(space);
        gallery.elsewhere = saved;
        let reconciled = state::reconcile(pictures, &shown);
        gallery.report = SpawnReport {
            restored: reconciled.restored.len(),
            hung: reconciled.restored.iter().filter(|(_, e)| e.hung).count(),
            fresh: reconciled.fresh.len(),
            dropped: reconciled.dropped,
        };
        for (picture, entry) in reconciled.restored {
            if let Some((position, rotation)) = entry.pose {
                gallery.spawn_canvas(picture, position, rotation, entry.scale, entry.hung);
            }
        }
        // Fresh pictures fall into piles alongside the restored canvases.
        gallery.spawn_piles(reconciled.fresh);
        gallery.source = Some(source);
        gallery.store = Some(store);
        // Persist the reconciled layout even if nothing ever moves: this
        // writes the fresh pile assignments and prunes the stale entries.
        gallery.debounce.schedule();
        gallery
    }

    /// A view-only room: `pictures` hang where the host says, fixed. Nothing
    /// can be picked up, there are no piles, and nothing is saved. The room
    /// raises [`Event::StandingInFront`] as the player comes to stand before a
    /// picture and leaves it, and [`Event::Activated`] when the player clicks
    /// one. The host may [`Gallery::hang`] and [`Gallery::take_away`] pictures
    /// while the room runs.
    pub fn view_only(pictures: Vec<HungPicture>) -> Self {
        Self::view_only_in(Space::Room, pictures)
    }

    /// [`Gallery::view_only`] in `space`.
    pub fn view_only_in(space: Space, pictures: Vec<HungPicture>) -> Self {
        let mut gallery = Self::empty_in(space);
        gallery.mode = Mode::ViewOnly;
        for picture in pictures {
            gallery.hang(picture);
        }
        gallery
    }

    /// True for a room made with [`Gallery::view_only`].
    pub fn is_view_only(&self) -> bool {
        self.mode == Mode::ViewOnly
    }

    /// View-only: hang one more picture. Returns its key, or `None` if the
    /// room is not view-only or already holds a picture with this id.
    pub fn hang(&mut self, hung: HungPicture) -> Option<CanvasKey> {
        if self.mode != Mode::ViewOnly || self.index_of(&hung.picture.id).is_some() {
            return None;
        }
        let scale = if hung.scale > 0.0 { hung.scale } else { 1.0 };
        Some(self.spawn_canvas(
            hung.picture,
            hung.pose.position,
            hung.pose.rotation,
            scale,
            true,
        ))
    }

    /// View-only: take a picture off the wall. Returns false if the room is
    /// not view-only or holds no such picture.
    pub fn take_away(&mut self, id: &PictureId) -> bool {
        if self.mode != Mode::ViewOnly || self.index_of(id).is_none() {
            return false;
        }
        self.remove_picture(id);
        true
    }

    /// View-only: the picture the player is standing in front of.
    pub fn standing_in_front(&self) -> Option<&PictureId> {
        let key = self.standing?;
        self.canvases
            .iter()
            .find(|c| c.key == key)
            .map(|c| &c.picture.id)
    }

    /// The picture under the crosshair within reach, as seen in the last
    /// rendered frame.
    fn picture_under_crosshair(&self) -> Option<&Canvas> {
        let hit = self.physics.cast_ray(
            self.camera.position,
            self.camera.forward(),
            crate::grab::PICKUP_RANGE,
            None,
        )?;
        self.canvases.iter().find(|c| c.body == hit.body)
    }

    /// What the saved state and the folder amounted to at startup.
    pub fn spawn_report(&self) -> &SpawnReport {
        &self.report
    }

    /// The layout changed: tell the host and schedule a save. A view-only
    /// room has no layout of its own to report or save.
    fn layout_changed(&mut self) {
        if self.mode == Mode::Arrange {
            self.events.push(Event::LayoutChanged);
            self.debounce.schedule();
        }
    }

    /// Write the current layout to the store now, cancelling any pending
    /// save. Call it when the room is closing.
    pub fn flush(&mut self) {
        self.debounce.cancel();
        let Some(store) = self.store.as_mut() else {
            return;
        };
        let mut document = self.elsewhere.clone();
        document.space = self.level.space();
        document.put(
            self.level.space(),
            SavedState::snapshot(&self.canvases, &self.physics),
        );
        if let Err(err) = store.save(&document.to_json()) {
            self.events.push(Event::SaveFailed(err));
        }
    }

    /// Every canvas, in spawn order.
    pub fn canvases(&self) -> &[Canvas] {
        &self.canvases
    }

    /// The canvas being carried, if any.
    pub fn held(&self) -> Option<CanvasKey> {
        self.grab.held()
    }

    fn index_of(&self, id: &PictureId) -> Option<usize> {
        self.canvases.iter().position(|c| &c.picture.id == id)
    }

    /// Drop fresh pictures into piles.
    fn spawn_piles(&mut self, pictures: Vec<Picture>) {
        let placements = piles::pile_placements(&pictures, self.level.room(), &mut self.rng);
        for (placement, picture) in placements.into_iter().zip(pictures) {
            self.spawn_canvas(picture, placement.position, placement.rotation, 1.0, false);
        }
    }

    /// A picture appeared while the room runs: drop it into the pile area. A
    /// picture already in the room is ignored (a snapshot and the watch may
    /// overlap).
    fn add_picture(&mut self, picture: Picture) {
        if self.index_of(&picture.id).is_some() {
            return;
        }
        let (position, rotation) =
            piles::drop_placement(&picture, self.level.room(), &mut self.rng);
        self.spawn_canvas(picture, position, rotation, 1.0, false);
        self.layout_changed();
    }

    pub(crate) fn spawn_canvas(
        &mut self,
        picture: Picture,
        position: Vec3,
        rotation: Quat,
        scale: f32,
        hung: bool,
    ) -> CanvasKey {
        let key = CanvasKey(self.next_key);
        self.next_key += 1;
        self.events.push(Event::PictureAdded {
            key,
            picture: picture.clone(),
        });
        self.lod.add(key);
        self.canvases.push(Canvas::spawn(
            &mut self.physics,
            key,
            picture,
            position,
            rotation,
            scale,
            hung,
        ));
        key
    }

    /// Remove a picture's canvas from wherever it is: carried, hung or loose.
    fn remove_picture(&mut self, id: &PictureId) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let canvas = self.canvases.remove(index);
        // The picture the player stood before is gone.
        if self.standing == Some(canvas.key) {
            self.standing = None;
            self.events.push(Event::StandingInFront(None));
        }
        // Tear down a carry cleanly before the body goes.
        self.grab.forget(canvas.key);
        self.lod.forget(canvas.key, &mut self.events);
        self.physics.remove_body(canvas.body);
        // It leaves every space it hung in, not only this one: a gap stays
        // where it was, and nothing else moves.
        for (_, hanging) in &mut self.elsewhere.hangings {
            hanging.forget(canvas.picture.id.as_str());
        }
        self.events.push(Event::PictureRemoved {
            key: canvas.key,
            id: canvas.picture.id,
        });
        // The next snapshot omits it, so its entry drops from the store.
        self.layout_changed();
    }

    /// Put the player's eye at `eye`, looking along `yaw` / `pitch` (radians;
    /// yaw 0 faces north along −Z). For a host that chooses where a visitor
    /// starts.
    pub fn place_player(&mut self, eye: Vec3, yaw: f32, pitch: f32) {
        self.player.place(&mut self.physics, eye, yaw, pitch);
        self.camera = self.true_camera();
    }

    /// Tell the room the load started by [`Event::LoadFull`] finished. `ok` is
    /// false if the picture could not be fetched or decoded.
    pub fn full_decoded(&mut self, key: CanvasKey, ok: bool) {
        self.lod.full_decoded(key, ok, &mut self.events);
    }

    /// The static level.
    pub fn level(&self) -> &Level {
        &self.level
    }

    /// The space shown.
    pub fn space(&self) -> Space {
        self.level.space()
    }

    /// Show another space ([532]). Every canvas leaves the old one (raising
    /// [`Event::PictureRemoved`]) and the player starts afresh at the new
    /// one's spawn. Arranging, the old space's hanging is kept and the new
    /// one's restored exactly; pictures it has never held drop into its
    /// piles; and the document, the new space with it, is written at once.
    /// View-only, the new space starts empty for the host to hang again.
    /// Returns false, doing nothing, if `space` is the one shown. The host
    /// gives the renderer the new [`Gallery::level`].
    pub fn switch_space(&mut self, space: Space) -> bool {
        let leaving = self.level.space();
        if space == leaving {
            return false;
        }
        let snapshot = SavedState::snapshot(&self.canvases, &self.physics);
        let mut pictures = Vec::with_capacity(self.canvases.len());
        for canvas in std::mem::take(&mut self.canvases) {
            self.lod.forget(canvas.key, &mut self.events);
            self.events.push(Event::PictureRemoved {
                key: canvas.key,
                id: canvas.picture.id.clone(),
            });
            pictures.push(canvas.picture);
        }
        if self.standing.take().is_some() {
            self.events.push(Event::StandingInFront(None));
        }
        self.level = Level::of(space);
        self.physics = Physics::new(&self.level);
        self.player = spawn_player(&self.level, &mut self.physics);
        self.camera = self.true_camera();
        self.grab = Grab::new();
        self.accumulator = 0.0;
        self.settle_pending = false;
        self.settle_was_active = false;
        if self.mode == Mode::Arrange {
            self.elsewhere.put(leaving, snapshot);
            let arriving = self.elsewhere.take(space);
            let reconciled = state::reconcile(pictures, &arriving);
            for (picture, entry) in reconciled.restored {
                if let Some((position, rotation)) = entry.pose {
                    self.spawn_canvas(picture, position, rotation, entry.scale, entry.hung);
                }
            }
            self.spawn_piles(reconciled.fresh);
            self.events.push(Event::LayoutChanged);
            self.flush();
        }
        true
    }

    /// The player.
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// The physics world.
    pub fn physics(&self) -> &Physics {
        &self.physics
    }

    /// The camera at the true physics pose, with no interpolation.
    fn true_camera(&self) -> Camera {
        Camera {
            position: self.player.eye(&self.physics),
            rotation: self.player.rotation(),
        }
    }

    /// Advance by one rendered frame. `raw_dt` is the true wall time since the
    /// previous frame in seconds (0 for the first).
    pub fn frame(&mut self, input: &Input, raw_dt: f32) {
        // Folder changes since the last frame.
        let changes = self
            .source
            .as_ref()
            .map(|source| source.poll_changes())
            .unwrap_or_default();
        for change in changes {
            match change {
                PictureChange::Added(picture) => self.add_picture(picture),
                PictureChange::Removed(id) => self.remove_picture(&id),
            }
        }

        // Input that arrived between frames, in the order the browser would
        // deliver it against the frame it was aimed at: a click and the wheel
        // act on the pose the last frame rendered (what the player saw), then
        // pointer travel turns the view.
        if input.captured {
            match self.mode {
                Mode::Arrange => {
                    let mut changed = false;
                    if input.interact {
                        changed |=
                            self.grab
                                .interact(&mut self.physics, &mut self.canvases, &self.camera);
                    }
                    if input.scroll != 0.0 {
                        changed |= self.grab.scroll(
                            &mut self.physics,
                            &mut self.canvases,
                            &self.camera,
                            input.scroll,
                        );
                    }
                    if changed {
                        self.layout_changed();
                    }
                }
                // View-only: a click on a picture activates it; nothing moves.
                Mode::ViewOnly => {
                    if input.interact
                        && let Some(id) =
                            self.picture_under_crosshair().map(|c| c.picture.id.clone())
                    {
                        self.events.push(Event::Activated(id));
                    }
                }
            }
            self.player.look(input.look_dx, input.look_dy);
        }

        let frame_dt = raw_dt.clamp(0.0, MAX_DT);
        self.accumulator += frame_dt;

        let mut steps = 0;
        while self.accumulator >= FIXED_DT && steps < MAX_SUBSTEPS {
            self.player.save_prev_state(&self.physics);
            for canvas in &mut self.canvases {
                canvas.save_prev(&self.physics);
            }
            self.player.update(FIXED_DT, input, &mut self.physics);
            // Drive the held canvas before the step resolves it, from the
            // truthful physics camera, so all three share one clock.
            let camera = self.true_camera();
            if self.grab.update(FIXED_DT, &mut self.physics, &camera) {
                self.layout_changed();
            }
            self.physics.step();
            self.accumulator -= FIXED_DT;
            steps += 1;
        }
        // On a long stall drop the backlog, but to just under one step rather
        // than zero: alpha 0 would render the previous pose, a step backwards.
        if steps == MAX_SUBSTEPS {
            self.accumulator = FIXED_DT * 0.999;
        }

        let alpha = self.accumulator / FIXED_DT;
        self.camera = Camera {
            position: self.player.eye_interpolated(&self.physics, alpha),
            rotation: self.player.rotation(),
        };
        // The placement preview is a render-side concern: once per frame, from
        // the pose this frame renders, so ghost, hint and click agree.
        self.grab
            .refresh_placement(&self.physics, &self.canvases, &self.camera);
        for canvas in &mut self.canvases {
            canvas.sync(&self.physics, alpha);
        }
        // Texture streaming reads the raw physics eye, not the interpolated
        // camera, which wanders by centimetres frame to frame.
        self.lod.update(
            self.player.eye(&self.physics),
            frame_dt,
            self.canvases.iter().map(|c| (c.key, c.position)),
            &mut self.events,
        );
        self.instances.clear();
        self.instances
            .extend(self.canvases.iter().map(|c| CanvasInstance {
                key: c.key,
                position: c.position,
                rotation: c.rotation,
                size: c.size(),
                tier: self.lod.tier(c.key),
            }));

        // View-only: which picture the player stands in front of, from the
        // raw physics eye like every other distance decision.
        if self.mode == Mode::ViewOnly {
            let now = view::standing_in_front(
                &self.physics,
                &self.canvases,
                self.player.eye(&self.physics),
                self.standing,
            );
            if now != self.standing {
                self.standing = now;
                let id = self.standing_in_front().cloned();
                self.events.push(Event::StandingInFront(id));
            }
        }

        // Settle save: when the last moving loose canvas comes to rest,
        // persist the settled layout. A carried canvas stays awake, so this
        // fires once everything is still again after a drop or the first
        // settling. Explicit changes are not gated by any of this.
        self.settle_accum += frame_dt;
        if self.settle_accum >= SETTLE_SCAN_INTERVAL {
            let since_last_scan = self.settle_accum;
            self.settle_accum %= SETTLE_SCAN_INTERVAL;
            self.settle_cooldown = (self.settle_cooldown - since_last_scan).max(0.0);
            let any_active = self.physics.any_dynamic_awake();
            if self.settle_was_active && !any_active {
                self.settle_pending = true;
            }
            self.settle_was_active = any_active;
            if self.settle_pending && !any_active && self.settle_cooldown == 0.0 {
                self.debounce.schedule();
                self.settle_pending = false;
                self.settle_cooldown = SETTLE_SAVE_COOLDOWN;
            }
        }
        // The debounce runs on wall time, clamped or not.
        if self.debounce.tick(raw_dt.max(0.0)) {
            self.flush();
        }

        // The hint only shows while the pointer is captured.
        self.hint = match (input.captured, self.mode) {
            (false, _) => None,
            (true, Mode::Arrange) => self.grab.hint(&self.physics, &self.canvases, &self.camera),
            (true, Mode::ViewOnly) => self.picture_under_crosshair().map(|_| Hint::Activate),
        };
        self.stats = FrameStats {
            substeps: steps,
            canvases: self.instances.len(),
            awake_bodies: self.physics.awake_dynamic_count(),
        };
    }

    /// The frame to draw.
    pub fn scene(&self) -> Scene<'_> {
        Scene {
            camera: self.camera,
            canvases: &self.instances,
            ghost: self.grab.ghost(),
        }
    }

    /// What a click would do right now, or `None`.
    pub fn hint(&self) -> Option<Hint> {
        self.hint
    }

    /// Counters for an overlay.
    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    /// Take the events raised since the last call.
    pub fn drain_events(&mut self) -> std::vec::Drain<'_, Event> {
        self.events.drain(..)
    }
}

/// The player at a level's spawn, standing on its floor.
fn spawn_player(level: &Level, physics: &mut Physics) -> Player {
    let ((x, z), yaw) = level.spawn();
    Player::at(physics, Vec3::new(x, SPAWN.y, z), yaw)
}

#[cfg(test)]
pub(crate) mod testing {
    //! An in-memory picture source for tests.

    use std::sync::Mutex;

    use crate::scene::Tier;
    use crate::source::{Picture, PictureChange, PictureId, PictureSource, SourceError};

    /// Pictures held in memory; `push` queues a change for the next poll.
    #[derive(Default)]
    pub struct MemorySource {
        pictures: Mutex<Vec<Picture>>,
        changes: Mutex<Vec<PictureChange>>,
    }

    pub fn picture(name: &str, width: u32, height: u32) -> Picture {
        Picture {
            id: PictureId::new(name),
            width,
            height,
        }
    }

    impl MemorySource {
        pub fn with(count: usize) -> Self {
            let source = Self::default();
            if let Ok(mut pictures) = source.pictures.lock() {
                pictures.extend((0..count).map(|i| picture(&format!("p{i:03}.png"), 2400, 3000)));
            }
            source
        }

        pub fn push(&self, change: PictureChange) {
            if let Ok(mut changes) = self.changes.lock() {
                changes.push(change);
            }
        }
    }

    impl PictureSource for MemorySource {
        fn list(&self) -> Result<Vec<Picture>, SourceError> {
            self.pictures
                .lock()
                .map(|p| p.clone())
                .map_err(|_| SourceError("poisoned".into()))
        }

        fn poll_changes(&self) -> Vec<PictureChange> {
            self.changes
                .lock()
                .map(|mut c| std::mem::take(&mut *c))
                .unwrap_or_default()
        }

        fn bytes(&self, id: &PictureId, _tier: Tier) -> Result<Vec<u8>, SourceError> {
            Err(SourceError(format!("{id} has no bytes in a test")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{MemorySource, picture};
    use super::*;
    use crate::player::{
        CAPSULE_HALF_HEIGHT, CAPSULE_RADIUS, CONTROLLER_OFFSET, EYE_OFFSET, MOVE_SPEED, SPAWN,
    };
    use crate::scene::Tier;
    use crate::source::MemoryStore;
    use glam::Vec3;

    const STAND_Y: f32 = CAPSULE_HALF_HEIGHT + CAPSULE_RADIUS;

    fn run(g: &mut Gallery, input: &Input, frames: u32) {
        for _ in 0..frames {
            g.frame(input, FIXED_DT);
        }
    }

    fn pos(g: &Gallery) -> Vec3 {
        g.player().translation(g.physics())
    }

    #[test]
    fn player_falls_from_spawn_and_stands_on_the_floor() {
        let mut g = Gallery::empty();
        assert_eq!(pos(&g), SPAWN);
        run(&mut g, &Input::default(), 120);
        let p = pos(&g);
        assert!(g.player().grounded());
        assert!(
            (p.y - STAND_Y).abs() <= CONTROLLER_OFFSET + 0.01,
            "y = {}",
            p.y
        );
        assert!((p.x - SPAWN.x).abs() < 1e-4 && (p.z - SPAWN.z).abs() < 1e-4);
    }

    #[test]
    fn walking_forward_moves_north_at_move_speed() {
        let mut g = Gallery::empty();
        run(&mut g, &Input::default(), 60);
        let start = pos(&g);
        let forward = Input {
            move_forward: 1.0,
            ..Input::default()
        };
        run(&mut g, &forward, 60);
        let moved = pos(&g) - start;
        // One second at 5 m/s, facing -Z.
        assert!((moved.z + 5.0).abs() < 0.05, "moved {moved:?}");
        assert!(moved.x.abs() < 1e-3);
    }

    #[test]
    fn diagonal_input_is_not_faster() {
        let mut g = Gallery::empty();
        run(&mut g, &Input::default(), 60);
        let start = pos(&g);
        let diag = Input {
            move_forward: 1.0,
            move_right: 1.0,
            ..Input::default()
        };
        run(&mut g, &diag, 30);
        let moved = pos(&g) - start;
        assert!(
            (moved.length() - 2.5).abs() < 0.05,
            "moved {}",
            moved.length()
        );
        assert!(moved.x > 0.0 && moved.z < 0.0);
    }

    #[test]
    fn walls_stop_the_player() {
        let mut g = Gallery::empty();
        run(&mut g, &Input::default(), 60);
        // South boundary wall inner face is at z = 10 - 0.4 = ... the south
        // strip cell row ends at z = 10; the wall's inner face is z = 9.6.
        let back = Input {
            move_forward: -1.0,
            ..Input::default()
        };
        run(&mut g, &back, 180);
        let p = pos(&g);
        let limit = 9.6 - CAPSULE_RADIUS;
        assert!(p.z <= limit + 1e-3, "went through the wall: z = {}", p.z);
        assert!(p.z > limit - 0.1, "stopped short: z = {}", p.z);
    }

    #[test]
    fn partitions_stop_the_player() {
        let mut g = Gallery::empty();
        run(&mut g, &Input::default(), 60);
        // Walk north from (0, 8): the fin at z = -8 spans x in [-1, 5].
        let forward = Input {
            move_forward: 1.0,
            ..Input::default()
        };
        run(&mut g, &forward, 400);
        let p = pos(&g);
        let limit = -8.0 + 0.2 + CAPSULE_RADIUS;
        assert!(p.z >= limit - 1e-3, "went through the fin: z = {}", p.z);
        assert!(p.z < limit + 0.1, "stopped short: z = {}", p.z);
    }

    #[test]
    fn jump_leaves_the_ground_and_lands() {
        let mut g = Gallery::empty();
        run(&mut g, &Input::default(), 60);
        let jump = Input {
            jump: true,
            ..Input::default()
        };
        run(&mut g, &jump, 2);
        let mut peak = 0.0_f32;
        for _ in 0..90 {
            g.frame(&Input::default(), FIXED_DT);
            peak = peak.max(pos(&g).y);
        }
        // v²/2g = 7.5² / 40 = 1.41 m above standing height.
        assert!(
            (peak - STAND_Y - 1.41).abs() < 0.12,
            "peak {}",
            peak - STAND_Y
        );
        assert!(g.player().grounded());
    }

    #[test]
    fn look_is_gated_on_capture_and_pitch_is_clamped() {
        let mut g = Gallery::empty();
        let loose = Input {
            look_dx: 100.0,
            look_dy: 100.0,
            ..Input::default()
        };
        g.frame(&loose, FIXED_DT);
        assert_eq!((g.player().yaw, g.player().pitch), (0.0, 0.0));
        let held = Input {
            captured: true,
            ..loose
        };
        g.frame(&held, FIXED_DT);
        assert!((g.player().yaw + 0.2).abs() < 1e-6);
        assert!((g.player().pitch + 0.2).abs() < 1e-6);
        let hard = Input {
            look_dy: -1.0e6,
            captured: true,
            ..Input::default()
        };
        g.frame(&hard, FIXED_DT);
        assert!((g.player().pitch - (std::f32::consts::FRAC_PI_2 - 0.01)).abs() < 1e-6);
    }

    #[test]
    fn frame_delta_is_clamped_and_substeps_are_capped() {
        let mut g = Gallery::empty();
        g.frame(&Input::default(), 10.0);
        assert_eq!(g.stats().substeps, MAX_SUBSTEPS);
        // The backlog is dropped to just under a step: next normal frame runs 1.
        g.frame(&Input::default(), FIXED_DT);
        assert_eq!(g.stats().substeps, 1);
    }

    #[test]
    fn camera_is_interpolated_between_physics_states() {
        let mut g = Gallery::empty();
        run(&mut g, &Input::default(), 60);
        let forward = Input {
            move_forward: 1.0,
            ..Input::default()
        };
        run(&mut g, &forward, 30);
        // Half a step: no sub-step runs, the camera sits between the two states.
        let before = pos(&g);
        g.frame(&forward, FIXED_DT * 0.5);
        assert_eq!(g.stats().substeps, 0);
        assert_eq!(pos(&g), before);
        let cam = g.scene().camera.position;
        // The camera sits half a step behind the current state (alpha 0.5).
        let expected_z = before.z + MOVE_SPEED * FIXED_DT * 0.5;
        assert!(
            (cam.z - expected_z).abs() < 2e-3,
            "cam {} expected {}",
            cam.z,
            expected_z
        );
        assert!((cam.y - (before.y + EYE_OFFSET)).abs() < 5e-3);
    }

    fn added(events: &[Event]) -> Vec<&str> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::PictureAdded { picture, .. } => Some(picture.id.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn pictures_from_the_source_fall_into_piles_and_settle() {
        let room = Level::compile().room();
        for seed in [1, 2, 3] {
            let source = Arc::new(MemorySource::with(30));
            let mut g = Gallery::new(source, Box::new(MemoryStore::default()), seed);
            let events: Vec<Event> = g.drain_events().collect();
            assert_eq!(added(&events).len(), 30);
            assert_eq!(added(&events)[0], "p000.png");
            run(&mut g, &Input::default(), 600);
            assert_eq!(g.scene().canvases.len(), 30);
            // Nothing escaped, nothing exploded, everything came to rest.
            for (canvas, instance) in g.canvases().iter().zip(g.scene().canvases) {
                assert!(!canvas.hung);
                let p = instance.position;
                assert!(p.is_finite() && instance.rotation.is_finite());
                assert!(p.x.abs() < room.width / 2.0 + 1.0, "seed {seed}: {p:?}");
                assert!(p.z.abs() < room.depth / 2.0 + 1.0, "seed {seed}: {p:?}");
                assert!(p.y > 0.0 && p.y < 1.2, "seed {seed}: {p:?}");
                assert_eq!(instance.size, Vec3::new(0.8, 1.0, 0.05));
                // At rest the drawn pose is the body's pose exactly.
                assert_eq!(g.physics().pose(canvas.body).map(|pose| pose.0), Some(p));
            }
            assert_eq!(g.stats().awake_bodies, 0, "seed {seed}: piles still moving");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_piles() {
        let layout = |seed| {
            let g = Gallery::new(
                Arc::new(MemorySource::with(20)),
                Box::new(MemoryStore::default()),
                seed,
            );
            g.canvases().iter().map(|c| c.position).collect::<Vec<_>>()
        };
        assert_eq!(layout(9), layout(9));
        assert_ne!(layout(9), layout(10));
    }

    #[test]
    fn live_add_and_remove_follow_the_source() {
        let source = Arc::new(MemorySource::with(2));
        let mut g = Gallery::new(
            Arc::clone(&source) as Arc<dyn PictureSource>,
            Box::new(MemoryStore::default()),
            1,
        );
        g.drain_events().for_each(drop);

        source.push(PictureChange::Added(picture("new.jpg", 1000, 500)));
        // A duplicate of a picture already present is ignored.
        source.push(PictureChange::Added(picture("p000.png", 2400, 3000)));
        g.frame(&Input::default(), FIXED_DT);
        let events: Vec<Event> = g.drain_events().collect();
        assert_eq!(added(&events), ["new.jpg"]);
        assert!(events.contains(&Event::LayoutChanged));
        assert_eq!(g.scene().canvases.len(), 3);
        assert_eq!(g.scene().canvases[2].size, Vec3::new(1.0, 0.5, 0.05));
        // It drops in from DROP_HEIGHT, face up, and lands.
        let start = g.canvases()[2].position;
        assert!(
            (start.y - (piles::DROP_HEIGHT + 0.025)).abs() < 0.01,
            "{start:?}"
        );
        run(&mut g, &Input::default(), 300);
        assert!(g.canvases()[2].position.y < 0.2);

        let bodies_before = g.physics().world.bodies.len();
        source.push(PictureChange::Removed(PictureId::new("p000.png")));
        source.push(PictureChange::Removed(PictureId::new("never-existed.png")));
        g.frame(&Input::default(), FIXED_DT);
        let events: Vec<Event> = g.drain_events().collect();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::PictureRemoved { id, .. } if id.as_str() == "p000.png"
        )));
        assert!(events.contains(&Event::LayoutChanged));
        assert_eq!(g.scene().canvases.len(), 2);
        assert_eq!(g.physics().world.bodies.len(), bodies_before - 1);
    }

    #[test]
    fn nearby_pictures_are_streamed_at_the_full_tier() {
        let source = Arc::new(MemorySource::with(60));
        let mut g = Gallery::new(source, Box::new(MemoryStore::default()), 4);
        g.drain_events().for_each(drop);
        let mut loads = 0;
        let mut uploads = 0;
        for _ in 0..240 {
            g.frame(&Input::default(), FIXED_DT);
            let events: Vec<Event> = g.drain_events().collect();
            for event in events {
                match event {
                    Event::LoadFull(key) => {
                        loads += 1;
                        g.full_decoded(key, true);
                    }
                    Event::UploadFull(_) => uploads += 1,
                    _ => {}
                }
            }
        }
        let full: Vec<&CanvasInstance> = g
            .scene()
            .canvases
            .iter()
            .filter(|c| c.tier == Tier::Full)
            .collect();
        assert!(full.len() >= crate::lod::NEAR_COUNT);
        assert!(full.len() <= crate::lod::NEAR_COUNT + crate::lod::HYSTERESIS);
        assert!(loads >= full.len() && uploads >= full.len());
        let eye = g.player().eye(g.physics());
        for instance in full {
            assert!(instance.position.distance(eye) <= crate::lod::DEMOTE_DISTANCE);
        }
    }

    /// The same scripted walks run through the JavaScript controller (Rapier
    /// 0.14, node, real level): no step may be lost, and the end points agree.
    #[test]
    fn scripted_walks_match_the_javascript_reference() {
        fn walk(script: &[(f32, f32, u32)]) -> (Vec3, u32) {
            let mut g = Gallery::empty();
            run(&mut g, &Input::default(), 60);
            let mut short = 0;
            let mut last = pos(&g);
            for &(move_forward, move_right, frames) in script {
                let input = Input {
                    move_forward,
                    move_right,
                    ..Input::default()
                };
                for _ in 0..frames {
                    g.frame(&input, FIXED_DT);
                    let p = pos(&g);
                    if Vec3::new(p.x - last.x, 0.0, p.z - last.z).length() < 0.07 {
                        short += 1;
                    }
                    last = p;
                }
            }
            (pos(&g), short)
        }
        // JS: final (0.000465, 0.920373, 0.929012), 0 short steps of 120.
        let (end, short) = walk(&[(1.0, 1.0, 30), (1.0, -1.0, 60), (1.0, 1.0, 30)]);
        assert_eq!(short, 0);
        assert!(
            (end - Vec3::new(0.000465, 0.920373, 0.929012)).length() < 0.02,
            "end {end:?}"
        );
        // JS: stopped by the fin at z = -7.479916 after 400 steps north.
        let (end, _) = walk(&[(1.0, 0.0, 400)]);
        assert!(
            (end.z + 7.479916).abs() < 0.01 && end.x.abs() < 0.01,
            "end {end:?}"
        );
    }
}
