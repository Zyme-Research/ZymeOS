//! `zyme-orb --bench [FOLDER]`: a scripted drag across the plane, in the
//! window, timing every frame: the work of the frame (the cells in view, the
//! layers that arrived, the draw), waiting for the GPU to finish it, reading
//! it back and handing it to Slint. And, separately, from one frame's start
//! to the next's, which holds whatever the event loop did between them:
//! Slint drawing the window, when it drew. The numbers are in `apps/orb.md`.

use std::time::Instant;

/// Frames in a run: 20 s at 60 a second, as Gallery's.
pub const FRAMES: u32 = 1200;
/// The wall it draws, in pixels.
pub const SIZE: (u32, u32) = (1920, 1080);

/// How far the view is dragged on frame `frame`, in pixels: steadily to the
/// left (840 px a second at 60 frames a second, a brisk drag) while swaying
/// up and down, so new cells and new pictures keep arriving from two sides.
pub fn script(frame: u32) -> (f64, f64) {
    (-14.0, 6.0 * (f64::from(frame) / 90.0).sin())
}

/// Nearest-rank percentile of sorted samples (`p` in 0..=100).
pub fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * sorted.len() as f32).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// The times as one line, named `what`.
pub fn summary(what: &str, samples: &[f32]) -> String {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mean = sorted.iter().sum::<f32>() / sorted.len().max(1) as f32;
    format!(
        "{what}  p50 {:.3} ms   p95 {:.3} ms   max {:.3} ms   mean {:.3} ms",
        percentile(&sorted, 50.0),
        percentile(&sorted, 95.0),
        sorted.last().copied().unwrap_or(0.0),
        mean,
    )
}

/// One run's measurements.
#[derive(Default)]
pub struct Bench {
    pub frame: u32,
    pub frame_ms: Vec<f32>,
    /// From each frame's start to the next's.
    pub between_ms: Vec<f32>,
    /// When the last frame began.
    began: Option<Instant>,
    /// The most cells drawn in a frame, and pictures put in layers in all.
    pub cells: usize,
    pub loaded: usize,
}

impl Bench {
    pub fn finished(&self) -> bool {
        self.frame >= FRAMES
    }

    /// One frame, begun at `began`, took `ms`. The first compiles pipelines
    /// and isn't counted, nor is the time from it to the next.
    pub fn record(&mut self, ms: f32, cells: usize, began: Instant) {
        if self.frame > 0 {
            self.frame_ms.push(ms);
        }
        if self.frame > 1
            && let Some(last) = self.began
        {
            self.between_ms.push(began.duration_since(last).as_secs_f32() * 1000.0);
        }
        self.began = Some(began);
        self.frame += 1;
        self.cells = self.cells.max(cells);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn percentiles_are_nearest_rank() {
        let sorted: Vec<f32> = (1..=100).map(|n| n as f32).collect();
        assert_eq!(percentile(&sorted, 50.0), 50.0);
        assert_eq!(percentile(&sorted, 95.0), 95.0);
        assert_eq!(percentile(&sorted, 100.0), 100.0);
        assert_eq!(percentile(&[3.0], 95.0), 3.0);
        assert_eq!(percentile(&[], 50.0), 0.0);
        assert_eq!(
            summary("frame", &[4.0, 1.0, 2.0, 3.0]),
            "frame  p50 2.000 ms   p95 4.000 ms   max 4.000 ms   mean 2.500 ms"
        );
    }

    #[test]
    fn the_script_crosses_many_tiles_and_the_first_frame_is_not_counted() {
        let travelled: f64 = (0..FRAMES).map(|frame| script(frame).0).sum();
        // Tiles are 1920 px wide in the bench's window.
        assert!(travelled.abs() / 1920.0 > 8.0);
        let mut bench = Bench::default();
        let start = Instant::now();
        for frame in 0..FRAMES {
            assert!(!bench.finished());
            bench.record(frame as f32, 100 + frame as usize % 7, start + Duration::from_millis(u64::from(frame) * 5));
        }
        assert!(bench.finished());
        assert_eq!((bench.frame_ms.len(), bench.frame_ms[0], bench.cells), (FRAMES as usize - 1, 1.0, 106));
        assert_eq!(bench.between_ms.len(), FRAMES as usize - 2);
        assert!(bench.between_ms.iter().all(|ms| (ms - 5.0).abs() < 1e-3));
    }
}
