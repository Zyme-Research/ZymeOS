//! The F3 overlay's numbers, ported from `src/perf.js`: always sampling,
//! rarely drawing. Every frame costs one write into a ring buffer; the
//! statistics and the text are recomposed a few times a second.

use gallery_render::{FrameInfo, ResourceInfo};

/// About 3 s of history at 60 Hz.
pub const SAMPLE_COUNT: usize = 180;
/// How often the text is recomposed, milliseconds.
pub const TEXT_INTERVAL_MS: f32 = 250.0;

/// Frame-time history and the composed overlay text.
pub struct PerfHud {
    pub visible: bool,
    samples: [f32; SAMPLE_COUNT],
    head: usize,
    count: usize,
    text_accum: f32,
    text: String,
}

impl Default for PerfHud {
    fn default() -> Self {
        Self {
            visible: false,
            samples: [0.0; SAMPLE_COUNT],
            head: 0,
            count: 0,
            text_accum: TEXT_INTERVAL_MS,
            text: String::new(),
        }
    }
}

/// Mean and "1 % low" (the mean of the slowest 1 % of frames, at least one)
/// of a set of frame times in milliseconds.
pub fn frame_stats(samples: &[f32]) -> Option<(f32, f32)> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f32::total_cmp);
    let average = sorted.iter().sum::<f32>() / sorted.len() as f32;
    let worst = ((sorted.len() as f32 / 100.0).round() as usize).max(1);
    let low = sorted[sorted.len() - worst..].iter().sum::<f32>() / worst as f32;
    Some((average, low))
}

impl PerfHud {
    /// F3: show or hide, refreshing on the very next frame.
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        self.text_accum = TEXT_INTERVAL_MS;
    }

    /// Whether F3's numbers are on.
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// The text to draw, if the overlay is showing.
    pub fn text(&self) -> Option<&str> {
        (self.visible && !self.text.is_empty()).then_some(self.text.as_str())
    }

    /// Record one rendered frame. `frame_ms` is the true, unclamped wall time
    /// since the previous frame: the clamp is a simulation guard and must not
    /// hide a hitch from the instrumentation.
    pub fn update(&mut self, frame_ms: f32, steps: u32, frame: FrameInfo, held: ResourceInfo) {
        self.samples[self.head] = frame_ms;
        self.head = (self.head + 1) % SAMPLE_COUNT;
        self.count = (self.count + 1).min(SAMPLE_COUNT);
        if !self.visible {
            return;
        }
        self.text_accum += frame_ms;
        if self.text_accum < TEXT_INTERVAL_MS {
            return;
        }
        self.text_accum = 0.0;
        let Some((average, low)) = frame_stats(&self.samples[..self.count]) else {
            return;
        };
        self.text = format!(
            "frame   {average:.2} ms   {:.0} fps\n\
             1% low  {low:.2} ms   {:.0} fps\n\
             steps   {steps}\n\
             calls   {}\n\
             tris    {}\n\
             progs   {}\n\
             tex     {}\n\
             geo     {}\n\
             texmem  {:.1} mb",
            1000.0 / average,
            1000.0 / low,
            frame.draw_calls,
            frame.triangles,
            held.pipelines,
            held.textures,
            held.meshes,
            held.texture_bytes as f64 / 1e6,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_percent_low_is_the_mean_of_the_slowest_frames() {
        assert_eq!(frame_stats(&[]), None);
        // 180 samples: the slowest 1 % is two frames.
        let mut samples = vec![10.0; 178];
        samples.extend([30.0, 50.0]);
        let (average, low) = frame_stats(&samples).expect("has samples");
        assert!((average - (1780.0 + 80.0) / 180.0).abs() < 1e-4);
        assert_eq!(low, 40.0);
        // Fewer than 100 samples: the single slowest frame.
        assert_eq!(frame_stats(&[5.0, 9.0, 7.0]), Some((7.0, 9.0)));
    }

    #[test]
    fn samples_always_but_composes_text_only_when_visible_and_due() {
        let mut hud = PerfHud::default();
        let info = FrameInfo {
            draw_calls: 204,
            triangles: 5000,
        };
        let held = ResourceInfo {
            pipelines: 4,
            textures: 29,
            meshes: 4,
            texture_bytes: 45_100_000,
        };
        for _ in 0..10 {
            hud.update(16.0, 1, info, held);
        }
        assert_eq!(hud.text(), None);
        // Toggling on shows statistics from the history already gathered.
        hud.toggle();
        hud.update(16.0, 2, info, held);
        let text = hud.text().expect("visible").to_owned();
        assert!(text.starts_with(
            "frame   16.00 ms   62 fps\n1% low  16.00 ms   62 fps\nsteps   2\ncalls   204\n"
        ));
        assert!(text.ends_with("texmem  45.1 mb"));
        // Not recomposed until 250 ms have passed.
        hud.update(100.0, 9, info, held);
        assert_eq!(hud.text(), Some(text.as_str()));
        hud.update(100.0, 9, info, held);
        hud.update(100.0, 9, info, held);
        assert!(hud.text().is_some_and(|t| t.contains("steps   9")));
        hud.toggle();
        assert_eq!(hud.text(), None);
    }
}
