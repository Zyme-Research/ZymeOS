//! Distance-based texture streaming decisions, ported from `src/lod.js`.
//!
//! Every canvas always has its thumbnail. This decides which canvases also
//! hold the full tier, and paces the work: how many loads run at once, how
//! many uploads a frame may make, and which retired textures stay cached. It
//! owns no pixels: it emits [`Event::LoadFull`], [`Event::UploadFull`] and
//! [`Event::FreeFull`] and is told when a load finishes.

use std::collections::{HashMap, VecDeque};

use glam::Vec3;

use crate::scene::{CanvasKey, Event, Tier};

/// How many canvases hold a full texture at once.
pub const NEAR_COUNT: usize = 12;
/// Sticky ranks past [`NEAR_COUNT`] a holder may fall to before losing it.
pub const HYSTERESIS: usize = 4;
/// A canvas must come this close (metres) to earn a full texture…
pub const PROMOTE_DISTANCE: f32 = 11.0;
/// …and retreat past this to lose it.
pub const DEMOTE_DISTANCE: f32 = 13.0;
/// Seconds between re-rankings.
pub const UPDATE_INTERVAL: f32 = 0.15;
/// Concurrent full-tier loads.
pub const MAX_IN_FLIGHT: usize = 3;
/// GPU uploads of a full texture per frame.
pub const UPLOADS_PER_FRAME: usize = 1;
/// Retired full textures kept for a cheap re-promotion.
pub const LRU_CAPACITY: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Full {
    /// No full texture anywhere.
    None,
    /// A load is queued behind the concurrency gate or in flight.
    Loading,
    /// Decoded (or cached) and waiting in the upload queue.
    Pending { uploaded: bool },
    /// On the canvas.
    Attached,
    /// Retired to the LRU.
    Cached { uploaded: bool },
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    want_full: bool,
    full: Full,
}

/// The streaming state of every canvas.
#[derive(Debug, Default)]
pub struct Lod {
    entries: HashMap<CanvasKey, Entry>,
    accum: f32,
    ranked: Vec<(CanvasKey, f32)>,
    /// Loads waiting for a free slot, first in first out.
    load_queue: VecDeque<CanvasKey>,
    in_flight: usize,
    /// Textures waiting for their one-per-frame upload.
    upload_queue: VecDeque<CanvasKey>,
    /// Retired textures, least recently retired first.
    lru: VecDeque<CanvasKey>,
}

impl Lod {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start tracking a canvas, on its thumbnail.
    pub fn add(&mut self, key: CanvasKey) {
        self.entries.insert(
            key,
            Entry {
                want_full: false,
                full: Full::None,
            },
        );
    }

    /// Stop tracking a removed canvas and free whatever full texture it has.
    pub fn forget(&mut self, key: CanvasKey, events: &mut Vec<Event>) {
        let Some(entry) = self.entries.remove(&key) else {
            return;
        };
        match entry.full {
            Full::None | Full::Loading => {}
            Full::Pending { .. } | Full::Attached | Full::Cached { .. } => {
                events.push(Event::FreeFull(key));
            }
        }
        self.lru.retain(|k| *k != key);
    }

    /// The tier a canvas is drawn with.
    pub fn tier(&self, key: CanvasKey) -> Tier {
        match self.entries.get(&key).map(|e| e.full) {
            Some(Full::Attached) => Tier::Full,
            _ => Tier::Thumb,
        }
    }

    /// Loads currently running on the host.
    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    /// Canvases drawn with the full tier.
    pub fn attached(&self) -> usize {
        self.entries
            .values()
            .filter(|e| e.full == Full::Attached)
            .count()
    }

    /// Retired textures held in the LRU.
    pub fn cached(&self) -> usize {
        self.lru.len()
    }

    /// The host finished (or failed) the load started by [`Event::LoadFull`].
    pub fn full_decoded(&mut self, key: CanvasKey, ok: bool, events: &mut Vec<Event>) {
        self.in_flight = self.in_flight.saturating_sub(1);
        match self.entries.get_mut(&key) {
            Some(entry) if entry.full == Full::Loading => {
                if ok {
                    // Decoded but not uploaded: the upload queue owns it from
                    // here, including deciding it is no longer wanted.
                    entry.full = Full::Pending { uploaded: false };
                    self.upload_queue.push_back(key);
                } else {
                    entry.full = Full::None;
                }
            }
            // The canvas was removed while this decoded.
            _ if ok => events.push(Event::FreeFull(key)),
            _ => {}
        }
        self.pump_loads(events);
    }

    /// Spend this frame's upload budget, then, every [`UPDATE_INTERVAL`],
    /// re-rank the canvases by distance from `eye` and reconcile each one.
    ///
    /// `eye` is the raw physics eye position, not the interpolated camera,
    /// which wanders by centimetres and would flip a canvas on a boundary.
    pub fn update(
        &mut self,
        eye: Vec3,
        dt: f32,
        positions: impl Iterator<Item = (CanvasKey, Vec3)>,
        events: &mut Vec<Event>,
    ) {
        // Uploads are budgeted per frame, so this runs before the throttle.
        self.drain_uploads(events);

        self.accum += dt;
        if self.accum < UPDATE_INTERVAL {
            return;
        }
        // Modulo, not zero: keeps the ticker's phase and cannot leave a debt.
        self.accum %= UPDATE_INTERVAL;
        if self.entries.is_empty() {
            return;
        }

        self.ranked.clear();
        self.ranked
            .extend(positions.map(|(key, position)| (key, position.distance(eye))));
        self.ranked.sort_by(|a, b| a.1.total_cmp(&b.1));

        for rank in 0..self.ranked.len() {
            let (key, d) = self.ranked[rank];
            let Some(entry) = self.entries.get_mut(&key) else {
                continue;
            };
            let has_full = matches!(
                entry.full,
                Full::Attached | Full::Loading | Full::Pending { .. }
            );
            // Hysteresis on both axes: a holder keeps its texture out to the
            // demote distance and the sticky ranks; a newcomer must come
            // inside the promote distance and the near set.
            entry.want_full = if has_full {
                d <= DEMOTE_DISTANCE && rank < NEAR_COUNT + HYSTERESIS
            } else {
                d <= PROMOTE_DISTANCE && rank < NEAR_COUNT
            };
            self.reconcile(key, events);
        }
        self.pump_loads(events);
    }

    fn drain_uploads(&mut self, events: &mut Vec<Event>) {
        let mut budget = UPLOADS_PER_FRAME;
        while budget > 0 {
            let Some(key) = self.upload_queue.pop_front() else {
                break;
            };
            let Some(entry) = self.entries.get_mut(&key) else {
                continue;
            };
            let Full::Pending { uploaded } = entry.full else {
                continue;
            };
            if !entry.want_full {
                // No longer wanted: keep it around, it costs no GPU work.
                self.cache(key, uploaded, events);
                continue;
            }
            entry.full = Full::Attached;
            if !uploaded {
                events.push(Event::UploadFull(key));
            }
            budget -= 1;
        }
    }

    fn cache(&mut self, key: CanvasKey, uploaded: bool, events: &mut Vec<Event>) {
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.full = Full::Cached { uploaded };
        }
        self.lru.push_back(key);
        while self.lru.len() > LRU_CAPACITY {
            if let Some(oldest) = self.lru.pop_front() {
                if let Some(entry) = self.entries.get_mut(&oldest) {
                    entry.full = Full::None;
                }
                events.push(Event::FreeFull(oldest));
            }
        }
    }

    /// Bring one canvas's texture into line with the tier it wants.
    fn reconcile(&mut self, key: CanvasKey, events: &mut Vec<Event>) {
        let Some(entry) = self.entries.get_mut(&key) else {
            return;
        };
        match (entry.want_full, entry.full) {
            (true, Full::Cached { uploaded }) => {
                // Cheap path: retired recently and still held.
                self.lru.retain(|k| *k != key);
                if uploaded {
                    entry.full = Full::Attached;
                } else {
                    entry.full = Full::Pending { uploaded: false };
                    self.upload_queue.push_back(key);
                }
            }
            (true, Full::None) => {
                entry.full = Full::Loading;
                self.load_queue.push_back(key);
            }
            (false, Full::Attached) => {
                // Back to the thumbnail; retire the full texture to the LRU so
                // walking back re-promotes for free.
                self.cache(key, true, events);
            }
            _ => {}
        }
    }

    /// Start queued loads while slots are free.
    fn pump_loads(&mut self, events: &mut Vec<Event>) {
        while self.in_flight < MAX_IN_FLIGHT {
            let Some(key) = self.load_queue.pop_front() else {
                break;
            };
            let Some(entry) = self.entries.get_mut(&key) else {
                continue;
            };
            if entry.full != Full::Loading {
                continue;
            }
            if !entry.want_full {
                // Demoted while queued: never start the fetch at all.
                entry.full = Full::None;
                continue;
            }
            self.in_flight += 1;
            events.push(Event::LoadFull(key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of canvases one metre apart along +X; the eye moves along it.
    struct Row {
        lod: Lod,
        keys: Vec<CanvasKey>,
        events: Vec<Event>,
    }

    impl Row {
        fn new(count: u32) -> Self {
            let mut lod = Lod::new();
            let keys: Vec<CanvasKey> = (0..count).map(CanvasKey).collect();
            for key in &keys {
                lod.add(*key);
            }
            Self {
                lod,
                keys,
                events: Vec::new(),
            }
        }

        fn positions(&self) -> Vec<(CanvasKey, Vec3)> {
            self.keys
                .iter()
                .map(|k| (*k, Vec3::new(k.0 as f32, 0.0, 0.0)))
                .collect()
        }

        /// One frame of `dt` seconds with the eye at `x`.
        fn frame(&mut self, x: f32, dt: f32) {
            let positions = self.positions();
            self.lod.update(
                Vec3::new(x, 0.0, 0.0),
                dt,
                positions.into_iter(),
                &mut self.events,
            );
        }

        /// Finish every load the host was asked to start.
        fn finish_loads(&mut self) {
            let started: Vec<CanvasKey> = self
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::LoadFull(k) => Some(*k),
                    _ => None,
                })
                .collect();
            self.events.retain(|e| !matches!(e, Event::LoadFull(_)));
            for key in started {
                self.lod.full_decoded(key, true, &mut self.events);
            }
        }

        /// Run frames, completing loads as they start, until nothing moves.
        fn settle(&mut self, x: f32) {
            for _ in 0..200 {
                self.frame(x, 1.0 / 60.0);
                self.finish_loads();
            }
        }

        fn count(&self, pick: fn(&Event) -> bool) -> usize {
            self.events.iter().filter(|e| pick(e)).count()
        }

        fn full(&self) -> Vec<u32> {
            self.keys
                .iter()
                .filter(|k| self.lod.tier(**k) == Tier::Full)
                .map(|k| k.0)
                .collect()
        }
    }

    #[test]
    fn nothing_happens_before_the_first_interval() {
        let mut row = Row::new(5);
        row.frame(0.0, 0.1);
        assert!(row.events.is_empty());
        row.frame(0.0, 0.06);
        assert!(!row.events.is_empty());
    }

    #[test]
    fn at_most_three_loads_run_at_once() {
        let mut row = Row::new(40);
        row.frame(0.0, UPDATE_INTERVAL);
        assert_eq!(
            row.count(|e| matches!(e, Event::LoadFull(_))),
            MAX_IN_FLIGHT
        );
        assert_eq!(row.lod.in_flight(), MAX_IN_FLIGHT);
        // The nearest three start first.
        assert_eq!(row.events, [0, 1, 2].map(|k| Event::LoadFull(CanvasKey(k))));
        // Finishing one starts exactly one more.
        row.events.clear();
        row.lod.full_decoded(CanvasKey(0), true, &mut row.events);
        assert_eq!(row.events, [Event::LoadFull(CanvasKey(3))]);
    }

    #[test]
    fn one_upload_per_frame() {
        let mut row = Row::new(40);
        row.frame(0.0, UPDATE_INTERVAL);
        row.finish_loads();
        row.events.clear();
        for expected in 1..=3 {
            row.frame(0.0, 0.001);
            assert_eq!(row.count(|e| matches!(e, Event::UploadFull(_))), expected);
        }
    }

    #[test]
    fn the_nearest_twelve_within_eleven_metres_get_the_full_tier() {
        let mut row = Row::new(40);
        row.settle(0.0);
        assert_eq!(row.full(), (0..12).collect::<Vec<_>>());

        // Only four canvases lie within 11 m of an eye 14.5 m before the row…
        let mut far = Row::new(40);
        far.settle(-8.0);
        assert_eq!(far.full(), vec![0, 1, 2, 3]);
        // …and none within 11 m of one 12 m before it.
        let mut farther = Row::new(40);
        farther.settle(-12.0);
        assert!(farther.full().is_empty());
    }

    #[test]
    fn a_holder_keeps_its_texture_through_the_dead_band() {
        let mut row = Row::new(1);
        row.settle(-10.5);
        assert_eq!(row.full(), vec![0]);
        // Between 11 m and 13 m it keeps what it has.
        row.settle(-12.5);
        assert_eq!(row.full(), vec![0]);
        // Past 13 m it loses it, and does not get it back at 12.5 m.
        row.settle(-13.5);
        assert!(row.full().is_empty());
        row.settle(-12.5);
        assert!(row.full().is_empty());
        row.settle(-10.5);
        assert_eq!(row.full(), vec![0]);
    }

    #[test]
    fn sticky_ranks_keep_a_holder_until_rank_sixteen() {
        let mut row = Row::new(40);
        row.settle(0.0);
        // Moving 3 m along the row pushes canvas 0 to rank 15 at most: kept.
        row.settle(3.4);
        assert!(row.full().contains(&0), "{:?}", row.full());
        // Further on it falls past rank 16 and is retired.
        row.settle(9.0);
        assert!(!row.full().contains(&0));
    }

    #[test]
    fn retired_textures_are_cached_and_re_promoted_for_free() {
        let mut row = Row::new(40);
        row.settle(0.0);
        row.events.clear();
        // Walk away far enough that 0..=5 retire, then come back.
        row.settle(14.0);
        let retired = row.lod.cached();
        assert!(retired > 0 && retired <= LRU_CAPACITY);
        let loads_out = row.count(|e| matches!(e, Event::LoadFull(_)));
        row.events.clear();
        row.settle(0.0);
        // Coming back re-loads fewer than it would with no cache, and the
        // cached ones needed neither a load nor an upload.
        let loads_back = row.count(|e| matches!(e, Event::LoadFull(_)));
        let uploads_back = row.count(|e| matches!(e, Event::UploadFull(_)));
        // The near twelve are back; holders past them stay within the sticky
        // ranks.
        let full = row.full();
        assert!((0..12).all(|k| full.contains(&k)), "{full:?}");
        assert!(full.len() <= NEAR_COUNT + HYSTERESIS);
        assert!(
            loads_back < 12,
            "re-loaded {loads_back} (walked out with {loads_out})"
        );
        assert_eq!(loads_back, uploads_back);
    }

    #[test]
    fn the_lru_holds_six_and_frees_the_oldest() {
        let mut row = Row::new(60);
        row.settle(0.0);
        row.events.clear();
        row.settle(40.0);
        assert_eq!(row.lod.cached(), LRU_CAPACITY);
        // Twelve retired, six kept, six freed.
        assert_eq!(
            row.count(|e| matches!(e, Event::FreeFull(_))),
            12 - LRU_CAPACITY
        );
        assert_eq!(row.lod.attached(), NEAR_COUNT);
    }

    #[test]
    fn a_load_demoted_while_queued_never_starts() {
        let mut row = Row::new(40);
        row.frame(0.0, UPDATE_INTERVAL);
        // 0, 1, 2 in flight; 3..12 queued. Jump far away before they start.
        row.events.clear();
        row.frame(-100.0, UPDATE_INTERVAL);
        for key in 0..3 {
            row.lod.full_decoded(CanvasKey(key), true, &mut row.events);
        }
        assert_eq!(row.count(|e| matches!(e, Event::LoadFull(_))), 0);
        // The three that did decode are cached rather than uploaded.
        for _ in 0..5 {
            row.frame(-100.0, 0.001);
        }
        assert_eq!(row.count(|e| matches!(e, Event::UploadFull(_))), 0);
        assert_eq!(row.lod.cached(), 3);
        assert!(row.full().is_empty());
    }

    #[test]
    fn forgetting_a_canvas_frees_its_texture() {
        let mut row = Row::new(3);
        row.settle(0.0);
        row.events.clear();
        row.lod.forget(CanvasKey(1), &mut row.events);
        assert_eq!(row.events, [Event::FreeFull(CanvasKey(1))]);
        assert_eq!(row.lod.tier(CanvasKey(1)), Tier::Thumb);
    }

    #[test]
    fn a_load_that_finishes_after_removal_is_freed() {
        let mut row = Row::new(3);
        row.frame(0.0, UPDATE_INTERVAL);
        row.events.clear();
        row.lod.forget(CanvasKey(0), &mut row.events);
        assert!(row.events.is_empty());
        row.lod.full_decoded(CanvasKey(0), true, &mut row.events);
        assert_eq!(row.events, [Event::FreeFull(CanvasKey(0))]);
        assert_eq!(row.lod.in_flight(), 2);
    }

    #[test]
    fn a_failed_load_is_retried_on_a_later_ranking() {
        let mut row = Row::new(1);
        row.frame(0.0, UPDATE_INTERVAL);
        row.events.clear();
        row.lod.full_decoded(CanvasKey(0), false, &mut row.events);
        assert_eq!(row.lod.tier(CanvasKey(0)), Tier::Thumb);
        row.frame(0.0, UPDATE_INTERVAL);
        assert_eq!(row.events, [Event::LoadFull(CanvasKey(0))]);
    }
}
