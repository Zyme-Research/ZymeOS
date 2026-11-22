//! The look: the eight numbers the panel changes, and the named presets kept
//! in Orb's settings file (`<config>/zyme/orb.json`, `zyme_io::settings`):
//! `look` is the one last shown, `presets` the saved ones by name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use zyme_io::settings::{self, Value};

use crate::lens;
use crate::tile::{self, Params};

/// One of the panel's controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Lens,
    Emboss,
    Width,
    Cells,
    Round,
    Gap,
    Seed,
    /// The wall's drift, in pixels a second (0: still).
    Orbit,
}

impl Control {
    pub const ALL: [Control; 8] = [
        Control::Lens,
        Control::Emboss,
        Control::Width,
        Control::Cells,
        Control::Round,
        Control::Gap,
        Control::Seed,
        Control::Orbit,
    ];

    /// Its name in the panel and its key in the settings file.
    pub fn name(self) -> &'static str {
        match self {
            Control::Lens => "lens",
            Control::Emboss => "emboss",
            Control::Width => "width",
            Control::Cells => "cells",
            Control::Round => "round",
            Control::Gap => "gap",
            Control::Seed => "seed",
            Control::Orbit => "orbit",
        }
    }

    /// The least and most it goes, and one step of an arrow key.
    pub fn range(self) -> (f32, f32, f32) {
        match self {
            // From a bulge that brings the plane a flat window's corners show
            // right up to the eye, to a lens that shrinks the whole endless
            // plane into a disc 0.7 of the window's diagonal across. Each
            // pixel is asked what it shows (`lens.rs`), so neither end
            // stretches or folds anything.
            Control::Lens => (-2.0, 1.0, 0.01),
            Control::Emboss => (0.0, 1.0, 0.01),
            Control::Width => (0.01, 0.6, 0.01),
            Control::Cells => (tile::FLOOR as f32, 64.0, 1.0),
            Control::Round => (0.0, 1.0, 0.01),
            Control::Gap => (0.0, 30.0, 0.5),
            Control::Seed => (0.0, 9999.0, 1.0),
            // Logical pixels a second; 0 is off.
            Control::Orbit => (0.0, 200.0, 1.0),
        }
    }

    /// Whole numbers only (a slider of whole steps).
    pub fn whole(self) -> bool {
        matches!(self, Control::Cells | Control::Seed | Control::Orbit)
    }

    /// The control of that name.
    pub fn named(name: &str) -> Option<Control> {
        Control::ALL.into_iter().find(|control| control.name() == name)
    }
}

/// How the orb looks. The defaults are the source's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Lens strength (the source's bow).
    pub lens: f32,
    /// Emboss strength, and its width as a share of the way to the centre.
    pub emboss: f32,
    pub width: f32,
    /// Cells a tile is asked for, before a small folder lowers it.
    pub cells: f32,
    pub round: f32,
    pub gap: f32,
    pub seed: f32,
    /// How fast the wall drifts on its own, in logical pixels a second;
    /// 0, the default, is still.
    pub orbit: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            lens: lens::BOW,
            emboss: 0.45,
            width: 0.18,
            cells: 28.0,
            round: 0.85,
            gap: 4.0,
            seed: 4752.0,
            orbit: 0.0,
        }
    }
}

impl Look {
    pub fn get(&self, control: Control) -> f32 {
        match control {
            Control::Lens => self.lens,
            Control::Emboss => self.emboss,
            Control::Width => self.width,
            Control::Cells => self.cells,
            Control::Round => self.round,
            Control::Gap => self.gap,
            Control::Seed => self.seed,
            Control::Orbit => self.orbit,
        }
    }

    /// Sets a control, kept inside its range (and whole, for a count).
    pub fn set(&mut self, control: Control, value: f32) {
        let (min, max, _) = control.range();
        let value = if value.is_finite() { value.clamp(min, max) } else { self.get(control) };
        let value = if control.whole() { value.round() } else { value };
        match control {
            Control::Lens => self.lens = value,
            Control::Emboss => self.emboss = value,
            Control::Width => self.width = value,
            Control::Cells => self.cells = value,
            Control::Round => self.round = value,
            Control::Gap => self.gap = value,
            Control::Seed => self.seed = value,
            Control::Orbit => self.orbit = value,
        }
    }

    /// `steps` arrow-key steps up or down.
    pub fn nudge(&mut self, control: Control, steps: f32) {
        let (_, _, step) = control.range();
        // Rounded to the step, so a hundred nudges don't drift.
        let value = ((self.get(control) + steps * step) / step).round() * step;
        self.set(control, value);
    }

    /// The tile this look asks for, for a folder of `pictures`.
    pub fn tile(&self, pictures: usize) -> Params {
        Params {
            seed: self.seed as u32,
            count: tile::cell_count(self.cells as u32, pictures),
            gap: self.gap,
            round: self.round,
        }
    }

    fn to_json(self) -> Value {
        Value::Object(
            Control::ALL.iter().map(|&control| (control.name().to_owned(), Value::from(self.get(control)))).collect(),
        )
    }

    /// What `value` says, each control it leaves out or garbles at its default.
    fn from_json(value: &Value) -> Look {
        let mut look = Look::default();
        for control in Control::ALL {
            if let Some(number) = value.get(control.name()).and_then(Value::as_f64) {
                look.set(control, number as f32);
            }
        }
        look
    }
}

/// Orb's settings file and what it holds.
pub struct Saved {
    file: Option<PathBuf>,
    pub presets: BTreeMap<String, Look>,
}

impl Saved {
    /// The user's: `orb.json` beside io.json. With no config folder nothing
    /// is kept.
    pub fn user() -> (Saved, Look) {
        let file = zyme_io::Config::open().and_then(|config| settings::beside(config.file(), crate::SLUG));
        Saved::open(file)
    }

    /// The presets in `file`, and the look last shown (the default at first).
    pub fn open(file: Option<PathBuf>) -> (Saved, Look) {
        let stored = file.as_deref().and_then(settings::read);
        let look = stored.as_ref().and_then(|stored| stored.get("look")).map(Look::from_json).unwrap_or_default();
        let presets = stored
            .as_ref()
            .and_then(|stored| stored.get("presets"))
            .and_then(Value::as_object)
            .map(|presets| presets.iter().map(|(name, look)| (name.clone(), Look::from_json(look))).collect())
            .unwrap_or_default();
        (Saved { file, presets }, look)
    }

    /// Keeps the look being shown, for the next start.
    pub fn keep_look(&self, look: Look) {
        self.store("look", look.to_json());
    }

    /// Saves `look` as the preset `name`, replacing one of that name.
    pub fn save(&mut self, name: &str, look: Look) {
        self.presets.insert(name.to_owned(), look);
        self.store_presets();
    }

    pub fn remove(&mut self, name: &str) {
        self.presets.remove(name);
        self.store_presets();
    }

    fn store_presets(&self) {
        let presets = self.presets.iter().map(|(name, look)| (name.clone(), look.to_json())).collect();
        self.store("presets", Value::Object(presets));
    }

    fn store(&self, key: &str, value: Value) {
        if let Some(file) = &self.file
            && let Err(err) = settings::store(file, key, Some(value))
        {
            eprintln!("[orb] could not write {}: {err}", Path::display(file));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_stays_in_its_range() {
        let mut look = Look::default();
        look.set(Control::Lens, 3.0);
        assert_eq!(look.lens, 1.0);
        look.set(Control::Lens, -3.0);
        assert_eq!(look.lens, -2.0);
        assert_eq!((Control::named("gap"), Control::named("zoom")), (Some(Control::Gap), None));
        look.set(Control::Cells, 2.0);
        assert_eq!(look.cells, tile::FLOOR as f32);
        look.set(Control::Seed, 12.6);
        assert_eq!(look.seed, 13.0);
        look.set(Control::Gap, f32::NAN);
        assert_eq!(look.gap, 4.0);
        look.set(Control::Emboss, 0.5);
        for _ in 0..7 {
            look.nudge(Control::Emboss, 1.0);
        }
        assert!((look.emboss - 0.57).abs() < 1e-6);
        look.nudge(Control::Cells, -100.0);
        assert_eq!(look.cells, 6.0);
        // The drift: whole pixels a second, from still to 200.
        assert_eq!(look.orbit, 0.0);
        look.nudge(Control::Orbit, -10.0);
        assert_eq!(look.orbit, 0.0);
        look.set(Control::Orbit, 20.4);
        assert_eq!(look.orbit, 20.0);
        look.set(Control::Orbit, 900.0);
        assert_eq!(look.orbit, 200.0);
    }

    #[test]
    fn the_default_look_is_the_sources() {
        let look = Look::default();
        assert_eq!(look.tile(1000), Params { seed: 4752, count: 28, gap: 4.0, round: 0.85 });
        assert_eq!(look.tile(9).count, 9);
        assert_eq!(look.tile(0).count, tile::FLOOR);
        // The lens and the emboss are the shader's and the orbit the view's; the
        // rest shape the tile.
        assert_eq!(Look { lens: 0.0, emboss: 1.0, width: 0.3, orbit: 50.0, ..look }.tile(1000), look.tile(1000));
        assert_ne!(Look { seed: 1.0, ..look }.tile(1000), look.tile(1000));
    }

    #[test]
    fn presets_and_the_look_are_kept_beside_whatever_else_is_there() {
        let dir = std::env::temp_dir().join(format!("zyme-orb-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("orb.json");
        settings::store(&file, "other", Some(Value::from(7))).expect("writes");

        let (mut saved, look) = Saved::open(Some(file.clone()));
        assert_eq!(look, Look::default());
        assert!(saved.presets.is_empty());
        let flat = Look { lens: 0.0, cells: 40.0, ..Look::default() };
        let deep = Look { emboss: 0.9, seed: 7.0, orbit: 35.0, ..Look::default() };
        saved.save("flat", flat);
        saved.save("deep", deep);
        saved.save("gone", deep);
        saved.remove("gone");
        saved.keep_look(flat);

        let (again, look) = Saved::open(Some(file.clone()));
        assert_eq!(look, flat);
        assert_eq!(again.presets.keys().collect::<Vec<_>>(), ["deep", "flat"]);
        assert_eq!(again.presets["deep"], deep);
        assert_eq!(settings::read(&file).expect("reads")["other"], 7);

        // A hand-edited file can't put a control outside its range.
        settings::store(&file, "look", Some(serde_json::json!({ "lens": 99, "cells": "many" }))).expect("writes");
        let (_, look) = Saved::open(Some(file.clone()));
        assert_eq!((look.lens, look.cells), (1.0, 28.0));

        // A file from before the lens went further loads as it was saved:
        // every old value is inside the new range.
        let old = serde_json::json!({
            "lens": -0.95, "emboss": 0.45, "width": 0.18, "cells": 28, "round": 0.85, "gap": 4, "seed": 4752
        });
        let presets = serde_json::json!({ "bulge": old, "shrunk": { "lens": 0.4 } });
        settings::store(&file, "presets", Some(presets)).expect("writes");
        let (saved, _) = Saved::open(Some(file.clone()));
        assert_eq!(saved.presets["bulge"], Look { lens: -0.95, ..Look::default() });
        assert_eq!(saved.presets["shrunk"], Look { lens: 0.4, ..Look::default() });
        // Saved before Orb could drift: still.
        assert_eq!(saved.presets["bulge"].orbit, 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_with_a_ground_loads_and_the_next_save_drops_it() {
        // [345] kept the ground's colour in the look; [362] made it black
        // again, so those keys are read past and not written back.
        let dir = std::env::temp_dir().join(format!("zyme-orb-ground-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("orb.json");
        let coloured = serde_json::json!({ "gap": 9, "ground-hue": 210, "ground-sat": 60, "ground-light": 30 });
        settings::store(&file, "look", Some(coloured.clone())).expect("writes");
        settings::store(&file, "presets", Some(serde_json::json!({ "blue": coloured }))).expect("writes");

        let (mut saved, look) = Saved::open(Some(file.clone()));
        let gapped = Look { gap: 9.0, ..Look::default() };
        assert_eq!(look, gapped);
        assert_eq!(saved.presets["blue"], gapped);

        saved.keep_look(look);
        saved.save("other", look);
        let stored = settings::read(&file).expect("reads");
        for written in [&stored["look"], &stored["presets"]["blue"], &stored["presets"]["other"]] {
            let keys = written.as_object().expect("an object").keys().collect::<Vec<_>>();
            assert!(keys.iter().all(|key| !key.starts_with("ground")), "{keys:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
