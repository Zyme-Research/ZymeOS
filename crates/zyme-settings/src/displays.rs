//! Displays ([145]): what each connected output shows and where it sits.
//!
//! Two sides meet here. **The outputs as they are** come from the
//! compositor through `wlr-output-management`, read by running
//! `wlr-randr --json` ([`parse_wlr_randr`]): the app never talks to Wayland
//! itself (`CONTEXT.md` §4.5). **The outputs as chosen** are the
//! `"displays"` area of `settings.json` ([`Displays`]), which the session's
//! generator turns into one Wayfire `[output:NAME]` section per output
//! ([`Displays::contribute`]), so a choice applies when Wayfire reloads its
//! file and survives a restart.
//!
//! ```json
//! "displays": {
//!   "outputs": {
//!     "HDMI-A-1": { "enabled": true, "mode": { "width": 1920, "height": 1080, "refresh": 60000 },
//!                   "scale": 1.25, "scale_auto": false, "position": { "x": 0, "y": 0 } }
//!   },
//!   "primary": "HDMI-A-1"
//! }
//! ```
//!
//! Refresh rates are kept in mHz, as Wayfire's `mode` takes them, so two
//! rates compare exactly. The arrangement maths ([`snap`], [`normalise`])
//! is in logical pixels (a mode divided by its scale), Wayfire's layout
//! coordinates.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::store::Settings;
use crate::wayfire::Overlay;

/// The area's name in `settings.json`.
pub const AREA: &str = "displays";

/// The scales the page offers, besides Auto: 100–200% in 25% steps.
pub const SCALES: [f64; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

/// A video mode: its size in pixels and its refresh rate in mHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
}

impl Mode {
    /// Wayfire's `mode` value: `1920x1080@60000`.
    pub fn wayfire(&self) -> String {
        format!("{}x{}@{}", self.width, self.height, self.refresh)
    }
}

/// Where an output's top left sits in the layout, in logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

/// One output as chosen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputSetting {
    pub enabled: bool,
    /// `None`: Wayfire's `auto`, the output's preferred mode.
    pub mode: Option<Mode>,
    /// The scale written; with `scale_auto`, the one [`auto_scale`] chose.
    pub scale: f64,
    /// The person chose Auto: the page shows it, and works the scale out
    /// again when the mode changes.
    pub scale_auto: bool,
    /// `None`: Wayfire's `auto`, placed beside the others.
    pub position: Option<Position>,
}

impl Default for OutputSetting {
    fn default() -> OutputSetting {
        OutputSetting { enabled: true, mode: None, scale: 1.0, scale_auto: false, position: None }
    }
}

impl OutputSetting {
    /// The keys of its `[output:NAME]` section: `mode`, `position`, `scale`.
    pub fn section(&self) -> Vec<(String, String)> {
        let mode = match (self.enabled, self.mode) {
            (false, _) => "off".to_owned(),
            (true, Some(mode)) => mode.wayfire(),
            (true, None) => "auto".to_owned(),
        };
        let position = self.position.map_or_else(|| "auto".to_owned(), |p| format!("{},{}", p.x, p.y));
        vec![("mode".to_owned(), mode), ("position".to_owned(), position), ("scale".to_owned(), scale_text(self.scale))]
    }
}

/// A scale as Wayfire reads it: `1`, `1.25`, `1.5`.
fn scale_text(scale: f64) -> String {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let text = format!("{scale:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The `"displays"` area.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Displays {
    /// Every output ever set, by connector name; one not connected now keeps
    /// its settings for when it's back.
    pub outputs: BTreeMap<String, OutputSetting>,
    /// The output the shell's bars go on. Wayfire has no key for it: the
    /// shell is to read it here (it doesn't yet; `core/shell.md`). Written
    /// even when `None`, so choosing none replaces a stored one.
    pub primary: Option<String>,
}

impl Displays {
    /// The area as stored.
    pub fn read(settings: &Settings) -> Displays {
        settings.area(AREA)
    }

    /// One `[output:NAME]` section per output, whole, in place of any the
    /// base has.
    pub fn contribute(&self, overlay: &mut Overlay) {
        for (name, output) in &self.outputs {
            overlay.section(&format!("output:{name}"), output.section());
        }
    }
}

/// One mode an output offers, as `wlr-randr` lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offered {
    pub mode: Mode,
    pub preferred: bool,
    pub current: bool,
}

/// An output as the compositor has it now.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub name: String,
    /// Its make and model, for the page: "Dell Inc. DELL U2720Q".
    pub description: String,
    pub enabled: bool,
    pub modes: Vec<Offered>,
    pub position: Position,
    pub scale: f64,
    pub transform: String,
    /// Its physical size in mm, `(0, 0)` where it's unknown (a VM's).
    pub physical: (u32, u32),
}

impl Output {
    pub fn current(&self) -> Option<Mode> {
        self.modes.iter().find(|m| m.current).map(|m| m.mode)
    }

    pub fn preferred(&self) -> Option<Mode> {
        self.modes.iter().find(|m| m.preferred).map(|m| m.mode).or_else(|| self.modes.first().map(|m| m.mode))
    }

    /// Its sizes, largest first, each once, with whether the preferred mode
    /// has it: the page's Resolution list.
    pub fn resolutions(&self) -> Vec<(u32, u32, bool)> {
        let preferred = self.preferred();
        let mut sizes: Vec<(u32, u32, bool)> = Vec::new();
        for offered in &self.modes {
            let (w, h) = (offered.mode.width, offered.mode.height);
            if !sizes.iter().any(|&(sw, sh, _)| (sw, sh) == (w, h)) {
                let is_preferred = preferred.is_some_and(|p| (p.width, p.height) == (w, h));
                sizes.push((w, h, is_preferred));
            }
        }
        sizes.sort_by(|a, b| (u64::from(b.0) * u64::from(b.1), b.0).cmp(&(u64::from(a.0) * u64::from(a.1), a.0)));
        sizes
    }

    /// The refresh rates (mHz) it offers at one size, fastest first, each
    /// once: the page's Refresh list.
    pub fn rates(&self, width: u32, height: u32) -> Vec<u32> {
        let mut rates: Vec<u32> = self
            .modes
            .iter()
            .filter(|m| (m.mode.width, m.mode.height) == (width, height))
            .map(|m| m.mode.refresh)
            .collect();
        rates.sort_unstable_by(|a, b| b.cmp(a));
        rates.dedup();
        rates
    }

    /// The mode at a new size: the same rate if it's offered there (within
    /// half a hertz, as 59.95 and 60 are one choice to a person), else the
    /// fastest.
    pub fn mode_at(&self, width: u32, height: u32, refresh: u32) -> Option<Mode> {
        let rates = self.rates(width, height);
        let refresh = rates
            .iter()
            .copied()
            .min_by_key(|rate| rate.abs_diff(refresh))
            .filter(|rate| rate.abs_diff(refresh) <= 500)
            .or_else(|| rates.first().copied())?;
        Some(Mode { width, height, refresh })
    }

    /// This output as a setting, as it is now: what the page starts from for
    /// an output that has none stored, and what a revert can go back to.
    pub fn as_setting(&self, stored: Option<&OutputSetting>) -> OutputSetting {
        OutputSetting {
            enabled: self.enabled,
            mode: self.current().or_else(|| stored.and_then(|s| s.mode)).or_else(|| self.preferred()),
            scale: if self.enabled { self.scale } else { stored.map_or(1.0, |s| s.scale) },
            scale_auto: stored.is_some_and(|s| s.scale_auto),
            position: Some(if self.enabled {
                self.position
            } else {
                stored.and_then(|s| s.position).unwrap_or_default()
            }),
        }
    }
}

/// The scale Auto picks: the output's density over 120 dpi (between a desk
/// monitor's 96 and a laptop's closer view), to the nearest 25%, between
/// 100% and 200%. Unknown sizes (a VM's) are 100%.
pub fn auto_scale(output: &Output, mode: Mode) -> f64 {
    let (mm, _) = output.physical;
    if mm == 0 || mode.width == 0 {
        return 1.0;
    }
    let dpi = f64::from(mode.width) / (f64::from(mm) / 25.4);
    ((dpi / 120.0) * 4.0).round().clamp(4.0, 8.0) / 4.0
}

/// `wlr-randr --json`'s list of outputs.
#[derive(Deserialize)]
struct RawOutput {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    make: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    physical_size: Option<RawSize>,
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    modes: Vec<RawMode>,
    #[serde(default)]
    position: Option<Position>,
    #[serde(default)]
    transform: Option<String>,
    #[serde(default)]
    scale: Option<f64>,
}

#[derive(Deserialize)]
struct RawSize {
    width: u32,
    #[serde(default)]
    height: u32,
}

#[derive(Deserialize)]
struct RawMode {
    width: u32,
    height: u32,
    /// Hz, as a float: 59.951.
    refresh: f64,
    #[serde(default)]
    preferred: bool,
    #[serde(default)]
    current: bool,
}

/// Parses `wlr-randr --json`. A disabled output has no position, transform
/// or scale; it reads as at 0,0, normal, 100%.
pub fn parse_wlr_randr(json: &[u8]) -> serde_json::Result<Vec<Output>> {
    let raw: Vec<RawOutput> = serde_json::from_slice(json)?;
    Ok(raw
        .into_iter()
        .map(|raw| {
            let made: Vec<&str> =
                [raw.make.as_deref(), raw.model.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect();
            let description = if made.is_empty() { raw.description.unwrap_or_default() } else { made.join(" ") };
            let modes = raw
                .modes
                .iter()
                .map(|m| Offered {
                    mode: Mode { width: m.width, height: m.height, refresh: hz_to_mhz(m.refresh) },
                    preferred: m.preferred,
                    current: m.current,
                })
                .collect();
            Output {
                name: raw.name,
                description,
                enabled: raw.enabled,
                modes,
                position: raw.position.unwrap_or_default(),
                scale: raw.scale.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0),
                transform: raw.transform.unwrap_or_else(|| "normal".to_owned()),
                physical: raw.physical_size.map_or((0, 0), |size| (size.width, size.height)),
            }
        })
        .collect())
}

fn hz_to_mhz(hz: f64) -> u32 {
    if hz.is_finite() && hz > 0.0 { (hz * 1000.0).round() as u32 } else { 0 }
}

/// A refresh rate for the page: `60.00 Hz`.
pub fn rate_label(mhz: u32) -> String {
    format!("{:.2} Hz", f64::from(mhz) / 1000.0)
}

/// An output's place and size in the layout, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

/// The logical size of a mode at a scale, turned by the transform: what it
/// takes up in the layout.
pub fn logical_size(mode: Mode, scale: f64, transform: &str) -> (i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (f64::from(mode.width) / scale).round() as i32;
    let h = (f64::from(mode.height) / scale).round() as i32;
    if transform.ends_with("90") || transform.ends_with("270") { (h, w) } else { (w, h) }
}

/// Where `rects[moving]` lands when dropped at `(x, y)`: against an edge of
/// another output, touching it along part of that edge, and lined up with
/// its near edge or far edge when within `pull` of it; never overlapping
/// any. The nearest such place wins. With no other output it stays where
/// it was dropped.
pub fn snap(rects: &[Rect], moving: usize, x: i32, y: i32, pull: i32) -> (i32, i32) {
    let Some(me) = rects.get(moving).copied() else { return (x, y) };
    let others: Vec<Rect> = rects.iter().enumerate().filter(|&(i, _)| i != moving).map(|(_, r)| *r).collect();
    if others.is_empty() {
        return (x, y);
    }
    // Along the shared edge: kept touching by at least one pixel, then
    // pulled to line up with the other's start or end.
    let along = |at: i32, len: i32, start: i32, other_len: i32| {
        let at = at.clamp(start - len + 1, start + other_len - 1);
        if (at - start).abs() <= pull {
            start
        } else if (at + len - (start + other_len)).abs() <= pull {
            start + other_len - len
        } else {
            at
        }
    };
    let mut best: Option<((i32, i32), i64)> = None;
    for other in &others {
        let beside = along(y, me.h, other.y, other.h);
        let over = along(x, me.w, other.x, other.w);
        let candidates = [
            (other.x + other.w, beside), // right of it
            (other.x - me.w, beside),    // left of it
            (over, other.y + other.h),   // below it
            (over, other.y - me.h),      // above it
        ];
        for (cx, cy) in candidates {
            let placed = Rect { x: cx, y: cy, ..me };
            if others.iter().any(|o| o.overlaps(&placed)) {
                continue;
            }
            let distance = i64::from(cx - x).pow(2) + i64::from(cy - y).pow(2);
            if best.is_none_or(|(_, d)| distance < d) {
                best = Some(((cx, cy), distance));
            }
        }
    }
    best.map_or((x, y), |(at, _)| at)
}

/// The layout moved so its top left is 0,0: Wayfire's positions start
/// there, and a drag left of the first output shouldn't leave negatives.
pub fn normalise(positions: &mut [Position]) {
    let (Some(min_x), Some(min_y)) = (positions.iter().map(|p| p.x).min(), positions.iter().map(|p| p.y).min()) else {
        return;
    };
    for p in positions {
        p.x -= min_x;
        p.y -= min_y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayfire::{apply, generate};
    use serde_json::json;

    /// What `wlr-randr --json` (0.4.1) prints for a laptop panel and an
    /// external monitor, the second switched off. Its shape, keys and float
    /// formats are the program's own (`print_state_json` in its main.c).
    pub(crate) const SAMPLE: &str = r#"[
  {
    "name": "eDP-1",
    "description": "BOE 0x0BCA (eDP-1)",
    "make": "BOE",
    "model": "0x0BCA",
    "serial": null,
    "physical_size": {
      "width": 309,
      "height": 174
    },
    "enabled": true,
    "modes": [
      {
        "width": 1920,
        "height": 1080,
        "refresh": 60.008000,
        "preferred": true,
        "current": true
      },
      {
        "width": 1920,
        "height": 1080,
        "refresh": 48.006000,
        "preferred": false,
        "current": false
      },
      {
        "width": 1280,
        "height": 720,
        "refresh": 59.855000,
        "preferred": false,
        "current": false
      }
    ],
    "position": {
      "x": 0,
      "y": 0
    },
    "transform": "normal",
    "scale": 1.250000,
    "adaptive_sync": false
  },
  {
    "name": "HDMI-A-1",
    "description": "Dell Inc. DELL U2720Q",
    "make": "Dell Inc.",
    "model": "DELL U2720Q",
    "serial": "ABC123",
    "physical_size": {
      "width": 600,
      "height": 340
    },
    "enabled": false,
    "modes": [
      {
        "width": 3840,
        "height": 2160,
        "refresh": 60.000000,
        "preferred": true,
        "current": false
      },
      {
        "width": 3840,
        "height": 2160,
        "refresh": 29.981000,
        "preferred": false,
        "current": false
      },
      {
        "width": 2560,
        "height": 1440,
        "refresh": 59.951000,
        "preferred": false,
        "current": false
      },
      {
        "width": 1920,
        "height": 1080,
        "refresh": 60.000000,
        "preferred": false,
        "current": false
      },
      {
        "width": 1920,
        "height": 1080,
        "refresh": 59.940000,
        "preferred": false,
        "current": false
      }
    ]
  }
]
"#;

    #[test]
    fn wlr_randr_json_reads_as_outputs_and_modes() {
        let outputs = parse_wlr_randr(SAMPLE.as_bytes()).expect("parse");
        assert_eq!(outputs.len(), 2);
        let panel = &outputs[0];
        assert_eq!(panel.name, "eDP-1");
        assert_eq!(panel.description, "BOE 0x0BCA");
        assert!(panel.enabled);
        assert_eq!(panel.current(), Some(Mode { width: 1920, height: 1080, refresh: 60_008 }));
        assert_eq!(panel.scale, 1.25);
        assert_eq!(panel.physical, (309, 174));
        assert_eq!(panel.modes.len(), 3);
        let monitor = &outputs[1];
        assert!(!monitor.enabled);
        assert_eq!(monitor.current(), None, "off, so no current mode");
        assert_eq!(monitor.preferred(), Some(Mode { width: 3840, height: 2160, refresh: 60_000 }));
        assert_eq!(monitor.position, Position::default(), "a disabled output has no position");
        assert_eq!(monitor.scale, 1.0);
        assert_eq!(monitor.description, "Dell Inc. DELL U2720Q");
    }

    #[test]
    fn modes_group_by_size_with_rates_fastest_first() {
        let outputs = parse_wlr_randr(SAMPLE.as_bytes()).expect("parse");
        let monitor = &outputs[1];
        assert_eq!(monitor.resolutions(), vec![(3840, 2160, true), (2560, 1440, false), (1920, 1080, false)]);
        assert_eq!(monitor.rates(3840, 2160), vec![60_000, 29_981]);
        assert_eq!(monitor.rates(1920, 1080), vec![60_000, 59_940]);
        // The same rate where the new size has it, else the fastest.
        assert_eq!(monitor.mode_at(2560, 1440, 60_000), Some(Mode { width: 2560, height: 1440, refresh: 59_951 }));
        assert_eq!(monitor.mode_at(3840, 2160, 29_981), Some(Mode { width: 3840, height: 2160, refresh: 29_981 }));
        assert_eq!(monitor.mode_at(3840, 2160, 48_000), Some(Mode { width: 3840, height: 2160, refresh: 60_000 }));
        assert_eq!(monitor.mode_at(800, 600, 60_000), None, "a size it doesn't offer");
        assert_eq!(rate_label(59_951), "59.95 Hz");
    }

    #[test]
    fn auto_scale_follows_density() {
        let outputs = parse_wlr_randr(SAMPLE.as_bytes()).expect("parse");
        let panel = &outputs[0];
        // 1920 px over 309 mm is 158 dpi.
        assert_eq!(auto_scale(panel, Mode { width: 1920, height: 1080, refresh: 60_000 }), 1.25);
        assert_eq!(auto_scale(&outputs[1], Mode { width: 3840, height: 2160, refresh: 60_000 }), 1.25);
        assert_eq!(auto_scale(&outputs[1], Mode { width: 1920, height: 1080, refresh: 60_000 }), 1.0);
        let vm = Output { physical: (0, 0), ..panel.clone() };
        assert_eq!(auto_scale(&vm, Mode { width: 1280, height: 800, refresh: 60_000 }), 1.0);
    }

    fn two_outputs() -> Displays {
        let mut displays = Displays::default();
        displays.outputs.insert(
            "eDP-1".to_owned(),
            OutputSetting {
                enabled: true,
                mode: Some(Mode { width: 1920, height: 1080, refresh: 60_008 }),
                scale: 1.25,
                scale_auto: false,
                position: Some(Position { x: 0, y: 0 }),
            },
        );
        displays.outputs.insert(
            "HDMI-A-1".to_owned(),
            OutputSetting {
                enabled: true,
                mode: Some(Mode { width: 3840, height: 2160, refresh: 60_000 }),
                scale: 1.5,
                scale_auto: false,
                position: Some(Position { x: 1536, y: 0 }),
            },
        );
        displays.primary = Some("HDMI-A-1".to_owned());
        displays
    }

    fn section<'a>(ini: &'a str, name: &str) -> &'a str {
        let header = format!("[{name}]\n");
        let start = ini.find(&header).unwrap_or_else(|| panic!("{name} in\n{ini}")) + header.len();
        let rest = &ini[start..];
        rest[..rest.find("\n[").unwrap_or(rest.len())].trim_end()
    }

    #[test]
    fn each_output_becomes_its_wayfire_section() {
        let mut settings = Settings::default();
        settings.set_area(AREA, &two_outputs()).expect("serialise");
        let base = "[core]\nplugins = foo\n\n[output:eDP-1]\nmode = auto\ntransform = 90\n";
        let ini = generate(base, &settings);
        assert_eq!(section(&ini, "output:eDP-1"), "mode = 1920x1080@60008\nposition = 0,0\nscale = 1.25");
        assert_eq!(section(&ini, "output:HDMI-A-1"), "mode = 3840x2160@60000\nposition = 1536,0\nscale = 1.5");
        assert!(ini.contains("[core]\nplugins = foo\n"), "the rest of the base as it was");
        assert!(!ini.contains("primary"), "Wayfire has no key for the primary output");
    }

    #[test]
    fn off_auto_and_whole_scales_read_as_wayfire_writes_them() {
        let mut displays = two_outputs();
        let hdmi = displays.outputs.get_mut("HDMI-A-1").expect("hdmi");
        hdmi.enabled = false;
        let edp = displays.outputs.get_mut("eDP-1").expect("edp");
        edp.mode = None;
        edp.position = None;
        edp.scale = 2.0;
        let mut overlay = Overlay::default();
        displays.contribute(&mut overlay);
        let ini = apply("", &overlay);
        assert_eq!(section(&ini, "output:eDP-1"), "mode = auto\nposition = auto\nscale = 2");
        assert!(section(&ini, "output:HDMI-A-1").starts_with("mode = off\n"));
    }

    #[test]
    fn the_area_round_trips_and_a_broken_one_is_the_defaults() {
        let mut settings = Settings::default();
        settings.set_area(AREA, &two_outputs()).expect("serialise");
        let again = Settings::from_json(&settings.to_json()).expect("parse");
        assert_eq!(Displays::read(&again), two_outputs());
        let broken = Settings::from_json(br#"{"displays": {"outputs": 3}}"#).expect("parse");
        assert_eq!(Displays::read(&broken), Displays::default());
        // A stored primary is replaced by none.
        let mut settings = again;
        settings.set_area(AREA, &Displays { primary: None, ..two_outputs() }).expect("serialise");
        assert_eq!(settings.get(AREA, "primary"), Some(&json!(null)));
    }

    #[test]
    fn passthrough_keys_still_win_over_an_output_section() {
        let mut settings = Settings::default();
        settings.set_area(AREA, &two_outputs()).expect("serialise");
        settings.set("wayfire", "output:eDP-1", json!({ "transform": "90", "scale": "1" }));
        let ini = generate("", &settings);
        let edp = section(&ini, "output:eDP-1");
        assert!(edp.lines().any(|line| line == "transform = 90"), "{edp}");
        assert!(edp.lines().any(|line| line == "scale = 1"), "{edp}");
    }

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn a_dropped_output_snaps_edge_to_edge() {
        let rects = [rect(0, 0, 1920, 1080), rect(2000, 300, 1280, 720)];
        // Dropped a little right of the first and lower: against its right
        // edge, where it was dropped vertically.
        assert_eq!(snap(&rects, 1, 2000, 300, 50), (1920, 300));
        // Near the top: lined up with it.
        assert_eq!(snap(&rects, 1, 1950, 30, 50), (1920, 0));
        // Near the bottom: bottoms lined up.
        assert_eq!(snap(&rects, 1, 1950, 340, 50), (1920, 360));
        // Dropped below the first, a little left: under it, left edges lined.
        assert_eq!(snap(&rects, 1, 20, 1200, 50), (0, 1080));
        // Dropped on top of the first: moved off it to the nearest edge.
        assert_eq!(snap(&rects, 1, 100, -500, 50), (100, -720));
        // Far away to the right and down: still touching, by a pixel at least.
        assert_eq!(snap(&rects, 1, 5000, 3000, 50), (1920, 1079));
    }

    #[test]
    fn a_lone_output_stays_where_it_is_dropped() {
        assert_eq!(snap(&[rect(0, 0, 100, 100)], 0, 40, 40, 10), (40, 40));
    }

    #[test]
    fn snapping_never_overlaps_a_third_output() {
        let rects = [rect(0, 0, 1000, 1000), rect(1000, 0, 1000, 1000), rect(3000, 0, 500, 500)];
        // Dropped at the first's right edge, where the second already is:
        // it goes somewhere free instead.
        let (x, y) = snap(&rects, 2, 1000, 0, 50);
        let placed = rect(x, y, 500, 500);
        assert!(!placed.overlaps(&rects[0]) && !placed.overlaps(&rects[1]), "{placed:?}");
    }

    #[test]
    fn the_layout_starts_at_its_top_left() {
        let mut positions = [Position { x: -1280, y: 200 }, Position { x: 0, y: 0 }];
        normalise(&mut positions);
        assert_eq!(positions, [Position { x: 0, y: 200 }, Position { x: 1280, y: 0 }]);
    }

    #[test]
    fn logical_sizes_divide_by_scale_and_turn() {
        let mode = Mode { width: 3840, height: 2160, refresh: 60_000 };
        assert_eq!(logical_size(mode, 1.5, "normal"), (2560, 1440));
        assert_eq!(logical_size(mode, 2.0, "90"), (1080, 1920));
        assert_eq!(logical_size(mode, 1.0, "flipped-270"), (2160, 3840));
    }
}
