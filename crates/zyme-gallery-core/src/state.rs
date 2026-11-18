//! Saved gallery state, ported from `src/persistence.js` and the reconcile
//! half of `src/piles.js`. The document is the version-1 `state.json` the
//! JavaScript build reads and writes, so a room arranged in either opens the
//! same in the other:
//!
//! ```json
//! {
//!   "version": 1,
//!   "canvases": {
//!     "<filename>": {
//!       "hung": false,
//!       "position": { "x": 0, "y": 0, "z": 0 },
//!       "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
//!       "wall": null,
//!       "scale": 1
//!     }
//!   }
//! }
//! ```
//!
//! This module only turns the document into poses and back. Where it is kept
//! is the [`crate::StateStore`]'s business.

use std::fmt::Write as _;

use glam::{Quat, Vec3};
use serde_json::Value;

use crate::canvas::Canvas;
use crate::physics::Physics;
use crate::source::Picture;

/// The schema version this build reads and writes.
pub const VERSION: u32 = 1;
/// Seconds after the last change before a save is written.
pub const DEBOUNCE: f32 = 2.0;

/// One canvas's saved entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedCanvas {
    /// Hung flush on a wall, as opposed to loose.
    pub hung: bool,
    /// Rigid-body translation and rotation. `None` if the entry had no usable
    /// pose; such a picture is treated as fresh.
    pub pose: Option<(Vec3, Quat)>,
    /// Uniform scale; 1 if absent or not positive.
    pub scale: f32,
}

/// The saved state. Read from a document the entries are in name order;
/// snapshotted from a room they are in spawn order, which is the order they
/// are written in. Nothing depends on the order: restoring follows the
/// folder's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedState {
    pub canvases: Vec<(String, SavedCanvas)>,
}

fn number(value: &Value, key: &str) -> Option<f32> {
    let n = value.get(key)?.as_f64()? as f32;
    n.is_finite().then_some(n)
}

fn vec3(value: Option<&Value>) -> Option<Vec3> {
    let v = value?;
    Some(Vec3::new(number(v, "x")?, number(v, "y")?, number(v, "z")?))
}

fn quat(value: Option<&Value>) -> Option<Quat> {
    let v = value?;
    let q = Quat::from_xyzw(
        number(v, "x")?,
        number(v, "y")?,
        number(v, "z")?,
        number(v, "w")?,
    );
    // A zero quaternion is not a rotation.
    (q.length_squared() > 1e-12).then(|| q.normalize())
}

impl SavedState {
    /// Read a document leniently. Anything unreadable yields the empty state
    /// (the room starts fresh, everything in the pile); an entry that is
    /// malformed loses only its own pose.
    pub fn parse(json: &str) -> Self {
        let Ok(Value::Object(root)) = serde_json::from_str::<Value>(json) else {
            return Self::default();
        };
        let Some(Value::Object(canvases)) = root.get("canvases") else {
            return Self::default();
        };
        let canvases = canvases
            .iter()
            .map(|(name, entry)| {
                let pose = vec3(entry.get("position")).zip(quat(entry.get("rotation")));
                let scale = number(entry, "scale").filter(|s| *s > 0.0).unwrap_or(1.0);
                let hung = entry.get("hung").and_then(Value::as_bool).unwrap_or(false);
                (name.clone(), SavedCanvas { hung, pose, scale })
            })
            .collect();
        Self { canvases }
    }

    /// The saved entry for a picture, if there is one.
    pub fn get(&self, name: &str) -> Option<&SavedCanvas> {
        self.canvases
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, entry)| entry)
    }

    /// Snapshot every live canvas straight off its rigid body. Only pictures
    /// that currently exist are written, so entries for deleted files are
    /// pruned the moment this is saved.
    pub fn snapshot(canvases: &[Canvas], physics: &Physics) -> Self {
        let canvases = canvases
            .iter()
            .filter_map(|canvas| {
                let pose = physics.pose(canvas.body)?;
                Some((
                    canvas.picture.id.as_str().to_owned(),
                    SavedCanvas {
                        hung: canvas.hung,
                        pose: Some(pose),
                        scale: canvas.scale,
                    },
                ))
            })
            .collect();
        Self { canvases }
    }

    /// The document: pretty-printed with two-space indents and a trailing
    /// newline, keys in the order the JavaScript writes them. Numbers are the
    /// exact `f32` values widened to double, as JavaScript prints them.
    pub fn to_json(&self) -> String {
        fn num(out: &mut String, value: f32) {
            let value = if value.is_finite() { value } else { 0.0 };
            // Display for f64 is the shortest text that round-trips.
            let _ = write!(out, "{}", f64::from(value));
        }
        fn field(out: &mut String, indent: &str, key: &str, value: f32, last: bool) {
            let _ = write!(out, "{indent}\"{key}\": ");
            num(out, value);
            out.push_str(if last { "\n" } else { ",\n" });
        }
        fn xyz(out: &mut String, v: Vec3) {
            out.push_str("{\n");
            field(out, "        ", "x", v.x, false);
            field(out, "        ", "y", v.y, false);
            field(out, "        ", "z", v.z, true);
            out.push_str("      }");
        }

        let mut out = String::from("{\n  \"version\": 1,\n  \"canvases\": {");
        let entries: Vec<_> = self
            .canvases
            .iter()
            .filter_map(|(name, entry)| Some((name, entry, entry.pose?)))
            .collect();
        for (index, (name, entry, (position, rotation))) in entries.iter().enumerate() {
            out.push_str(if index == 0 { "\n" } else { ",\n" });
            // serde_json escapes the name exactly as JSON.stringify would.
            let key = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".into());
            let _ = writeln!(out, "    {key}: {{");
            let _ = writeln!(out, "      \"hung\": {},", entry.hung);
            out.push_str("      \"position\": ");
            xyz(&mut out, *position);
            out.push_str(",\n      \"rotation\": {\n");
            field(&mut out, "        ", "x", rotation.x, false);
            field(&mut out, "        ", "y", rotation.y, false);
            field(&mut out, "        ", "z", rotation.z, false);
            field(&mut out, "        ", "w", rotation.w, true);
            out.push_str("      },\n      \"wall\": ");
            if entry.hung {
                // The front (+Z) faces out along the wall's inward normal.
                xyz(&mut out, *rotation * Vec3::Z);
            } else {
                out.push_str("null");
            }
            out.push_str(",\n      \"scale\": ");
            num(&mut out, entry.scale);
            out.push_str("\n    }");
        }
        out.push_str(if entries.is_empty() {
            "}\n}\n"
        } else {
            "\n  }\n}\n"
        });
        out
    }
}

/// The folder snapshot set against the saved state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reconciled {
    /// In both, with a saved pose: restore exactly.
    pub restored: Vec<(Picture, SavedCanvas)>,
    /// In the folder only (or saved without a pose): into the pile.
    pub fresh: Vec<Picture>,
    /// In the state only: the file is gone; nothing spawns and the entry is
    /// pruned on the next save.
    pub dropped: Vec<String>,
}

/// Reconcile the folder snapshot against the saved state.
pub fn reconcile(pictures: Vec<Picture>, state: &SavedState) -> Reconciled {
    let dropped = state
        .canvases
        .iter()
        .filter(|(name, _)| !pictures.iter().any(|p| p.id.as_str() == name))
        .map(|(name, _)| name.clone())
        .collect();
    let mut out = Reconciled {
        dropped,
        ..Reconciled::default()
    };
    for picture in pictures {
        match state.get(picture.id.as_str()) {
            Some(entry) if entry.pose.is_some() => out.restored.push((picture, *entry)),
            _ => out.fresh.push(picture),
        }
    }
    out
}

/// Coalesces rapid changes into one write [`DEBOUNCE`] seconds after the last.
#[derive(Debug, Default)]
pub struct Debounce {
    remaining: Option<f32>,
}

impl Debounce {
    /// Something changed: (re)start the countdown.
    pub fn schedule(&mut self) {
        self.remaining = Some(DEBOUNCE);
    }

    /// Drop any pending save (one was just written).
    pub fn cancel(&mut self) {
        self.remaining = None;
    }

    /// True if a save is waiting.
    pub fn pending(&self) -> bool {
        self.remaining.is_some()
    }

    /// Advance by `dt` seconds of wall time. True when the save is due.
    pub fn tick(&mut self, dt: f32) -> bool {
        let Some(remaining) = self.remaining.as_mut() else {
            return false;
        };
        *remaining -= dt;
        if *remaining > 0.0 {
            return false;
        }
        self.remaining = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::PictureId;

    /// Two entries exactly as the JavaScript build wrote them (a loose canvas
    /// from a real `data/state.json`, and a hung, resized one), plus entries a
    /// careless hand might leave behind.
    const FROM_JS: &str = r#"{
  "version": 1,
  "canvases": {
    "composition_20260621_155253.png": {
      "hung": false,
      "position": {
        "x": -1.7264511585235596,
        "y": 0.07234473526477814,
        "z": -0.7166165113449097
      },
      "rotation": {
        "x": 0.20507434010505676,
        "y": 0.702928364276886,
        "z": 0.6618751883506775,
        "w": -0.16049131751060486
      },
      "wall": null,
      "scale": 1
    },
    "on the \"wall\".jpg": {
      "hung": true,
      "position": { "x": 0, "y": 1.5199999809265137, "z": 9.555000305175781 },
      "rotation": { "x": 0, "y": 1, "z": 0, "w": 6.123234262925839e-17 },
      "wall": { "x": 1.2246468525851679e-16, "y": 0, "z": -1 },
      "scale": 1.1618342399597168
    },
    "no-pose.png": { "hung": false, "wall": null, "scale": 1 },
    "bad-numbers.png": { "hung": true, "position": { "x": "a", "y": 0, "z": 0 }, "rotation": null }
  }
}
"#;

    fn picture(name: &str) -> Picture {
        Picture {
            id: PictureId::new(name),
            width: 2400,
            height: 3000,
        }
    }

    #[test]
    fn reads_what_the_javascript_wrote() {
        let state = SavedState::parse(FROM_JS);
        assert_eq!(state.canvases.len(), 4);
        let loose = *state
            .get("composition_20260621_155253.png")
            .expect("present");
        assert!(!loose.hung);
        assert_eq!(loose.scale, 1.0);
        let (position, rotation) = loose.pose.expect("has a pose");
        // The doubles are exact float32 values: nothing is lost reading them.
        assert_eq!(
            position,
            Vec3::new(-1.726_451_2, 0.072_344_735, -0.716_616_5)
        );
        assert_eq!(f64::from(position.x), -1.7264511585235596);
        assert!((rotation.length() - 1.0).abs() < 1e-6);
        assert_eq!(f64::from(rotation.y), 0.702928364276886);

        let hung = state.get("on the \"wall\".jpg").expect("present");
        assert!(hung.hung);
        assert_eq!(hung.scale, 1.161_834_2);
        assert_eq!(hung.pose.map(|p| p.0), Some(Vec3::new(0.0, 1.52, 9.555)));

        // Entries without a usable pose keep their name but restore nothing.
        assert_eq!(state.get("no-pose.png").map(|e| e.pose), Some(None));
        assert_eq!(state.get("bad-numbers.png").map(|e| e.pose), Some(None));
    }

    #[test]
    fn anything_unreadable_is_the_empty_state() {
        for text in [
            "",
            "not json",
            "[]",
            "{}",
            r#"{"canvases": 3}"#,
            r#"{"version": 1}"#,
        ] {
            assert_eq!(SavedState::parse(text), SavedState::default(), "{text:?}");
        }
        assert_eq!(
            SavedState::default().to_json(),
            "{\n  \"version\": 1,\n  \"canvases\": {}\n}\n"
        );
    }

    #[test]
    fn writes_the_document_the_javascript_writes() {
        // In the order a room would snapshot them.
        let parsed = SavedState::parse(FROM_JS);
        let state = SavedState {
            canvases: ["composition_20260621_155253.png", "on the \"wall\".jpg"]
                .iter()
                .filter_map(|name| Some(((*name).to_owned(), *parsed.get(name)?)))
                .collect(),
        };
        let json = state.to_json();
        // Poseless entries are not written; the two real ones are, byte for
        // byte as JSON.stringify(state, null, 2) + "\n" prints them.
        let expected_head = r#"{
  "version": 1,
  "canvases": {
    "composition_20260621_155253.png": {
      "hung": false,
      "position": {
        "x": -1.7264511585235596,
        "y": 0.07234473526477814,
        "z": -0.7166165113449097
      },
      "rotation": {
        "x": 0.20507434010505676,
        "y": 0.702928364276886,
        "z": 0.6618751883506775,
        "w": -0.16049131751060486
      },
      "wall": null,
      "scale": 1
    },
    "on the \"wall\".jpg": {
      "hung": true,
"#;
        assert!(json.starts_with(expected_head), "{json}");
        assert!(
            json.ends_with("      \"scale\": 1.1618342399597168\n    }\n  }\n}\n"),
            "{json}"
        );
        // A hung canvas records its front normal as the wall.
        assert!(json.contains("\"wall\": {\n        \"x\": "));

        // Reading it back gives the same poses, exactly.
        let again = SavedState::parse(&json);
        assert_eq!(again.canvases.len(), 2);
        for (name, entry) in &again.canvases {
            assert_eq!(Some(entry), state.get(name));
        }
        assert_eq!(again.to_json(), json);
    }

    #[test]
    fn reconcile_restores_piles_and_drops() {
        let state = SavedState::parse(FROM_JS);
        let pictures = vec![
            picture("new.png"),
            picture("composition_20260621_155253.png"),
            picture("no-pose.png"),
        ];
        let r = reconcile(pictures, &state);
        // In both with a pose: restored.
        assert_eq!(r.restored.len(), 1);
        assert_eq!(
            r.restored[0].0.id.as_str(),
            "composition_20260621_155253.png"
        );
        // Folder only, or saved without a pose: fresh, in folder order.
        let fresh: Vec<&str> = r.fresh.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(fresh, ["new.png", "no-pose.png"]);
        // State only: dropped.
        assert_eq!(r.dropped, ["bad-numbers.png", "on the \"wall\".jpg"]);

        // No state at all: everything is fresh.
        let r = reconcile(vec![picture("a.png")], &SavedState::default());
        assert_eq!(
            (r.restored.len(), r.fresh.len(), r.dropped.len()),
            (0, 1, 0)
        );
    }

    #[test]
    fn debounce_fires_once_two_seconds_after_the_last_change() {
        let mut debounce = Debounce::default();
        assert!(!debounce.tick(10.0));
        debounce.schedule();
        assert!(!debounce.tick(1.5));
        // Another change restarts the wait.
        debounce.schedule();
        assert!(!debounce.tick(1.5));
        assert!(debounce.pending());
        assert!(debounce.tick(0.6));
        assert!(!debounce.pending());
        assert!(!debounce.tick(10.0));
        debounce.schedule();
        debounce.cancel();
        assert!(!debounce.tick(10.0));
    }
}
