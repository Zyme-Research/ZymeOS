//! Quality ([309], `apps/gallery.md` §2): one choice, Auto, High, Medium or
//! Low, that bundles the cheap knobs the room has: anti-aliasing, the
//! full-size picture copy, texture filtering and the render scale.
//!
//! The choice is `settings.json`'s `gallery` area, set in Gallery's own menu
//! (Quality ▸, [529]; `zyme_settings::gallery` holds it and Auto's rule); [`Chooser`]
//! reads it at start and looks again every 500 ms, as `zyme` looks at
//! io.json. `--quality` names one for a run instead, and then the file isn't
//! followed.
//!
//! **High is the port as it was**: 4× MSAA, 1024 px copies, anisotropy 4,
//! the room drawn at the window's size. Medium and Low were set before any
//! weak machine was measured (`apps/gallery.md` §6), so they are guesses on
//! the careful side, to be moved by the numbers.

use std::time::{Duration, Instant};

use gallery_render::RenderOptions;
use zyme_settings::gallery::{Adapter, Kind, Level, Quality};
use zyme_settings::{Follow, Store};

/// How often settings.json is looked at (one `stat`) for a new choice.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// What a level comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bundle {
    /// Samples per pixel: 4 (anti-aliased) or 1.
    pub samples: u32,
    /// Longest edge of the full-size copy a canvas gets up close, pixels.
    pub full_edge: u32,
    /// Anisotropy of every mipmapped texture; 1 is none.
    pub anisotropy: u16,
    /// The room's size beside the window's, each way: below 1 it is drawn
    /// smaller and scaled up (`upscale`).
    pub scale: f32,
}

/// The levels' values. High's are the renderer's own defaults, so High is
/// what the room always looked like.
pub fn bundle(level: Level) -> Bundle {
    match level {
        Level::High => Bundle {
            samples: gallery_render::SAMPLE_COUNT,
            full_edge: gallery_render::pictures::FULL_EDGE,
            anisotropy: gallery_render::ANISOTROPY,
            scale: 1.0,
        },
        Level::Medium => Bundle {
            samples: 4,
            full_edge: 1024,
            anisotropy: 2,
            scale: 0.75,
        },
        Level::Low => Bundle {
            samples: 1,
            full_edge: 512,
            anisotropy: 1,
            scale: 0.5,
        },
    }
}

impl Bundle {
    /// With `--msaa`'s samples instead of the level's, if it was given.
    pub fn with_samples(self, samples: Option<u32>) -> Self {
        Self {
            samples: samples.unwrap_or(self.samples),
            ..self
        }
    }

    /// What the renderer is built with.
    pub fn options(&self) -> RenderOptions {
        RenderOptions {
            samples: self.samples,
            anisotropy: self.anisotropy,
        }
    }

    /// In a line, for the benchmark's report.
    pub fn describe(&self) -> String {
        format!(
            "{}, {} px full copies, anisotropy {}, render scale {:.0}%",
            if self.samples > 1 {
                "4x MSAA"
            } else {
                "no MSAA"
            },
            self.full_edge,
            self.anisotropy,
            self.scale * 100.0
        )
    }
}

/// wgpu's device type as Auto's rule names it.
pub fn kind(device: wgpu::DeviceType) -> Kind {
    match device {
        wgpu::DeviceType::DiscreteGpu => Kind::Discrete,
        wgpu::DeviceType::IntegratedGpu => Kind::Integrated,
        wgpu::DeviceType::VirtualGpu => Kind::Virtual,
        wgpu::DeviceType::Cpu => Kind::Software,
        wgpu::DeviceType::Other => Kind::Unknown,
    }
}

/// The facts Auto's rule reads, from the adapter the room is drawn on.
pub fn facts(info: &wgpu::AdapterInfo) -> Adapter<'_> {
    Adapter {
        kind: kind(info.device_type),
        gl: info.backend == wgpu::Backend::Gl,
        name: &info.name,
    }
}

/// The choice and the level it came to, as the F3 text and the log say it:
/// "auto: high", or "low" for one chosen outright.
pub fn label(choice: Quality, level: Level) -> String {
    let level = level.label().to_lowercase();
    if choice == Quality::Auto {
        format!("auto: {level}")
    } else {
        level
    }
}

/// The level for a command with no window (`--bench`, `--screenshot`):
/// `--quality`'s, else High, never settings.json's, so a measurement doesn't
/// move with the person's settings. Logged.
pub fn for_command(given: Option<Quality>, info: &wgpu::AdapterInfo) -> (Quality, Level) {
    let choice = given.unwrap_or(Quality::High);
    let level = choice.level(&facts(info));
    eprintln!("[gallery] quality {}", label(choice, level));
    (choice, level)
}

/// The choice, kept in step with settings.json.
pub struct Chooser {
    /// The file, followed; `None` with `--quality` or no config folder.
    follow: Option<Follow>,
    choice: Quality,
    looked: Instant,
}

impl Chooser {
    /// The user's: `forced` (`--quality`) if given, else settings.json's
    /// `gallery` area, followed.
    pub fn user(forced: Option<Quality>) -> Self {
        Self::with(forced, Store::open())
    }

    /// `forced` if given, else what `store` holds, followed; Auto with
    /// neither.
    pub fn with(forced: Option<Quality>, store: Option<Store>) -> Self {
        let follow = match forced {
            Some(_) => None,
            None => store.map(Follow::new),
        };
        let choice = forced.unwrap_or_else(|| {
            follow.as_ref().map_or(Quality::Auto, |follow| {
                zyme_settings::gallery::quality(follow.settings())
            })
        });
        Self {
            follow,
            choice,
            looked: Instant::now(),
        }
    }

    pub fn choice(&self) -> Quality {
        self.choice
    }

    /// A choice made in Gallery's menu ([383], where it is set since
    /// [529]): written to settings.json's `gallery` area while the file is
    /// followed; for this run alone under `--quality`. Returns whether it
    /// changed.
    pub fn choose(&mut self, choice: Quality) -> bool {
        if let Some(follow) = &self.follow
            && let Err(err) = follow
                .store()
                .change(|settings| zyme_settings::gallery::set_quality(settings, choice))
        {
            eprintln!("[gallery] could not keep the quality: {err}");
        }
        let changed = choice != self.choice;
        self.choice = choice;
        changed
    }

    /// Looks at settings.json if it's been [`FOLLOW_EVERY`] since the last
    /// look. Returns whether the choice changed.
    pub fn poll(&mut self, now: Instant) -> bool {
        if now.duration_since(self.looked) < FOLLOW_EVERY {
            return false;
        }
        self.looked = now;
        let Some(follow) = self.follow.as_mut() else {
            return false;
        };
        if !follow.refresh() {
            return false;
        }
        let choice = zyme_settings::gallery::quality(follow.settings());
        let changed = choice != self.choice;
        self.choice = choice;
        changed
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use zyme_settings::gallery::set_quality;

    use super::*;

    /// A folder of its own, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("zyme-gallery-quality-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            Self(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.join("zyme").join(zyme_settings::store::FILE))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn high_is_the_renderer_as_it_was() {
        let high = bundle(Level::High);
        assert_eq!(
            high,
            Bundle {
                samples: 4,
                full_edge: 1024,
                anisotropy: 4,
                scale: 1.0
            }
        );
        assert_eq!(high.options(), RenderOptions::default());
    }

    #[test]
    fn each_level_asks_no_more_than_the_one_above() {
        let levels = [Level::High, Level::Medium, Level::Low].map(bundle);
        for pair in levels.windows(2) {
            let (above, below) = (pair[0], pair[1]);
            assert!(below.samples <= above.samples);
            assert!(below.full_edge <= above.full_edge);
            assert!(below.anisotropy <= above.anisotropy);
            assert!(below.scale <= above.scale);
            assert_ne!(above, below);
        }
        let low = bundle(Level::Low);
        // Never below the thumbnail, and something is still drawn.
        assert!(low.full_edge >= gallery_render::pictures::THUMB_EDGE);
        assert!(low.scale > 0.0 && low.anisotropy >= 1 && low.samples >= 1);
    }

    #[test]
    fn msaa_on_the_command_line_wins_over_the_level() {
        assert_eq!(bundle(Level::High).with_samples(Some(1)).samples, 1);
        assert_eq!(bundle(Level::Low).with_samples(Some(4)).samples, 4);
        assert_eq!(bundle(Level::Low).with_samples(None), bundle(Level::Low));
    }

    #[test]
    fn device_types_map_to_the_rules_kinds() {
        assert_eq!(kind(wgpu::DeviceType::DiscreteGpu), Kind::Discrete);
        assert_eq!(kind(wgpu::DeviceType::IntegratedGpu), Kind::Integrated);
        assert_eq!(kind(wgpu::DeviceType::VirtualGpu), Kind::Virtual);
        assert_eq!(kind(wgpu::DeviceType::Cpu), Kind::Software);
        assert_eq!(kind(wgpu::DeviceType::Other), Kind::Unknown);
    }

    #[test]
    fn the_label_names_what_auto_chose() {
        assert_eq!(label(Quality::Auto, Level::Medium), "auto: medium");
        assert_eq!(label(Quality::Low, Level::Low), "low");
    }

    #[test]
    fn nothing_saved_is_auto_and_a_forced_choice_ignores_the_file() {
        let scratch = Scratch::new("start");
        assert_eq!(Chooser::with(None, None).choice(), Quality::Auto);
        assert_eq!(
            Chooser::with(None, Some(scratch.store())).choice(),
            Quality::Auto
        );
        scratch
            .store()
            .change(|settings| set_quality(settings, Quality::Low))
            .expect("saves");
        assert_eq!(
            Chooser::with(None, Some(scratch.store())).choice(),
            Quality::Low
        );
        let mut forced = Chooser::with(Some(Quality::High), Some(scratch.store()));
        assert_eq!(forced.choice(), Quality::High);
        scratch
            .store()
            .change(|settings| set_quality(settings, Quality::Medium))
            .expect("saves");
        assert!(!forced.poll(Instant::now() + FOLLOW_EVERY));
        assert_eq!(forced.choice(), Quality::High);
    }

    #[test]
    fn follows_a_change_while_open() {
        let scratch = Scratch::new("follow");
        let mut chooser = Chooser::with(None, Some(scratch.store()));
        let later = |n: u32| Instant::now() + FOLLOW_EVERY * n;
        assert!(!chooser.poll(later(1)), "nothing changed");
        scratch
            .store()
            .change(|settings| set_quality(settings, Quality::Low))
            .expect("saves");
        // Not looked at again inside the half second.
        assert!(!chooser.poll(later(1)));
        assert_eq!(chooser.choice(), Quality::Auto);
        assert!(chooser.poll(later(3)));
        assert_eq!(chooser.choice(), Quality::Low);
        // Another area's change isn't a new choice.
        scratch
            .store()
            .change(|settings| settings.set("sound", "volume", 40.into()))
            .expect("saves");
        assert!(!chooser.poll(later(5)));
        // Back to Auto: the field is gone.
        scratch
            .store()
            .change(|settings| set_quality(settings, Quality::Auto))
            .expect("saves");
        assert!(chooser.poll(later(7)));
        assert_eq!(chooser.choice(), Quality::Auto);
    }
}
