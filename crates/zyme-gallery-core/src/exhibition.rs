//! An exhibition ([534]): a space's hanging, made to be shared and opened
//! elsewhere as a read-only visit. This module is the `.gal` file's
//! manifest, `manifest.json`, and nothing of the file itself: the binary
//! zips the manifest with Gallery's copies of the pictures, and unpacks
//! them again, since the core touches no disk.
//!
//! ```json
//! {
//!   "format": "zyme-gallery-exhibition",
//!   "version": 1,
//!   "space": "hall",
//!   "description": "Ten from the summer",
//!   "pictures": [
//!     {
//!       "file": "001.jpg",
//!       "width": 2400,
//!       "height": 3000,
//!       "position": { "x": -6, "y": 1.6, "z": -9.555 },
//!       "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
//!       "scale": 1.25
//!     }
//!   ]
//! }
//! ```
//!
//! `file` is a picture's name in the file's `pictures/` folder (a bare
//! name, never a path); `width` and `height` are the picture's own pixels
//! as Gallery read them, which set the canvas's proportions, so the copy's
//! rounding doesn't change its shape; `position` and `rotation` are the
//! canvas's centre and turn, straight off its body as the room's saved
//! state has them; `scale` its size (1 is a one-metre longest edge). Only
//! hung pictures are exhibited: the piles and anything loose stay at home.
//! The description is plain text, possibly empty.
//!
//! A manifest is read strictly, since a `.gal` comes from anywhere: an
//! unknown format, a newer version, an unknown space, a picture whose name
//! could reach outside its folder, a number that isn't finite or a size
//! that isn't positive refuses the whole file.

use glam::{Quat, Vec3};
use serde_json::{Map, Value, json};

use crate::gallery::Gallery;
use crate::level::{HangPose, Space};
use crate::source::{Picture, PictureId};
use crate::view::HungPicture;

/// The manifest's `format`, naming what the zip is.
pub const FORMAT: &str = "zyme-gallery-exhibition";
/// The manifest version this build writes and the newest it reads.
pub const VERSION: u64 = 1;
/// The longest description kept, in characters. A longer one is cut.
pub const MAX_DESCRIPTION: usize = 2000;
/// The most pictures an exhibition holds: more than any space's walls take.
pub const MAX_PICTURES: usize = 2000;
/// The longest picture name, in bytes.
pub const MAX_NAME: usize = 128;
/// The extensions a picture in an exhibition may have, lower case.
pub const PICTURE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// One hung picture of an exhibition.
#[derive(Debug, Clone, PartialEq)]
pub struct Exhibited {
    /// Its name in the file's `pictures/` folder.
    pub file: String,
    /// The picture's own pixels, which set the canvas's proportions.
    pub width: u32,
    pub height: u32,
    /// The canvas's centre and turn.
    pub position: Vec3,
    pub rotation: Quat,
    /// Uniform scale; 1 is a one-metre longest edge.
    pub scale: f32,
}

/// An exhibition: the space it hangs in, what it says about itself, and
/// where each picture hangs.
#[derive(Debug, Clone, PartialEq)]
pub struct Exhibition {
    pub space: Space,
    pub description: String,
    pub pictures: Vec<Exhibited>,
}

/// Whether `name` may be a picture's name in an exhibition: a bare file
/// name with a picture's extension, nothing that could climb out of the
/// folder it's unpacked into (no separator, no `..`, no drive), and no
/// control characters.
pub fn is_picture_name(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
        && PICTURE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
}

/// `description` as kept: trimmed and cut to [`MAX_DESCRIPTION`].
pub fn tidy_description(description: &str) -> String {
    description.trim().chars().take(MAX_DESCRIPTION).collect()
}

impl Exhibition {
    /// The hanging of the space `gallery` shows: every hung canvas, at its
    /// pose straight off its body, named by its picture's id until the host
    /// renames it to the copy it writes (`file`).
    pub fn of(gallery: &Gallery, description: &str) -> Exhibition {
        let pictures = gallery
            .canvases()
            .iter()
            .filter(|canvas| canvas.hung)
            .filter_map(|canvas| {
                let (position, rotation) = gallery.physics().pose(canvas.body)?;
                Some(Exhibited {
                    file: canvas.picture.id.as_str().to_owned(),
                    width: canvas.picture.width,
                    height: canvas.picture.height,
                    position,
                    rotation,
                    scale: canvas.scale,
                })
            })
            .collect();
        Exhibition {
            space: gallery.space(),
            description: tidy_description(description),
            pictures,
        }
    }

    /// The pictures as a view-only room hangs them
    /// ([`Gallery::view_only_in`]), each named by its `file`.
    pub fn hung(&self) -> Vec<HungPicture> {
        self.pictures
            .iter()
            .map(|exhibited| HungPicture {
                picture: Picture {
                    id: PictureId::new(&exhibited.file),
                    width: exhibited.width,
                    height: exhibited.height,
                },
                pose: HangPose {
                    position: exhibited.position,
                    rotation: exhibited.rotation,
                },
                scale: exhibited.scale,
            })
            .collect()
    }

    /// The read-only room the exhibition is: its space, its pictures where
    /// they hung, nothing to pick up and nothing saved.
    pub fn visit(&self) -> Gallery {
        Gallery::view_only_in(self.space, self.hung())
    }

    /// The manifest, pretty-printed with a trailing newline.
    pub fn to_json(&self) -> String {
        let xyz =
            |v: Vec3| json!({ "x": f64::from(v.x), "y": f64::from(v.y), "z": f64::from(v.z) });
        let pictures: Vec<Value> = self
            .pictures
            .iter()
            .map(|p| {
                json!({
                    "file": p.file,
                    "width": p.width,
                    "height": p.height,
                    "position": xyz(p.position),
                    "rotation": {
                        "x": f64::from(p.rotation.x),
                        "y": f64::from(p.rotation.y),
                        "z": f64::from(p.rotation.z),
                        "w": f64::from(p.rotation.w),
                    },
                    "scale": f64::from(p.scale),
                })
            })
            .collect();
        let manifest = json!({
            "format": FORMAT,
            "version": VERSION,
            "space": self.space.slug(),
            "description": self.description,
            "pictures": pictures,
        });
        let mut out = serde_json::to_string_pretty(&manifest).unwrap_or_default();
        out.push('\n');
        out
    }

    /// Read a manifest, strictly (the module's notes say what's refused).
    pub fn parse(json: &str) -> Result<Exhibition, String> {
        let root: Value =
            serde_json::from_str(json).map_err(|err| format!("the manifest isn't JSON: {err}"))?;
        let root = root.as_object().ok_or("the manifest isn't an object")?;
        if root.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err("not a Gallery exhibition".into());
        }
        let version = root
            .get("version")
            .and_then(Value::as_u64)
            .ok_or("the manifest has no version")?;
        if version == 0 || version > VERSION {
            return Err(format!(
                "made by a newer Gallery (version {version}; this one reads {VERSION})"
            ));
        }
        let slug = root
            .get("space")
            .and_then(Value::as_str)
            .ok_or("the manifest names no space")?;
        let space = Space::from_slug(slug).ok_or_else(|| format!("an unknown space, {slug:?}"))?;
        let description = match root.get("description") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => tidy_description(text),
            Some(_) => return Err("the description isn't text".into()),
        };
        let listed = root
            .get("pictures")
            .and_then(Value::as_array)
            .ok_or("the manifest lists no pictures")?;
        if listed.len() > MAX_PICTURES {
            return Err(format!(
                "too many pictures ({}; at most {MAX_PICTURES})",
                listed.len()
            ));
        }
        let mut pictures = Vec::with_capacity(listed.len());
        for (index, entry) in listed.iter().enumerate() {
            let exhibited = entry
                .as_object()
                .and_then(exhibited)
                .ok_or_else(|| format!("picture {} isn't readable", index + 1))?;
            if pictures
                .iter()
                .any(|other: &Exhibited| other.file == exhibited.file)
            {
                return Err(format!("{} is listed twice", exhibited.file));
            }
            pictures.push(exhibited);
        }
        Ok(Exhibition {
            space,
            description,
            pictures,
        })
    }
}

fn finite(value: &Map<String, Value>, key: &str) -> Option<f32> {
    let n = value.get(key)?.as_f64()? as f32;
    n.is_finite().then_some(n)
}

fn exhibited(entry: &Map<String, Value>) -> Option<Exhibited> {
    let file = entry.get("file")?.as_str()?;
    if !is_picture_name(file) {
        return None;
    }
    let pixels = |key: &str| -> Option<u32> {
        let n = u32::try_from(entry.get(key)?.as_u64()?).ok()?;
        (n > 0).then_some(n)
    };
    let position = entry.get("position")?.as_object()?;
    let rotation = entry.get("rotation")?.as_object()?;
    let position = Vec3::new(
        finite(position, "x")?,
        finite(position, "y")?,
        finite(position, "z")?,
    );
    let rotation = Quat::from_xyzw(
        finite(rotation, "x")?,
        finite(rotation, "y")?,
        finite(rotation, "z")?,
        finite(rotation, "w")?,
    );
    // A zero quaternion is not a rotation.
    if rotation.length_squared() < 1e-12 {
        return None;
    }
    let scale = finite(entry, "scale").filter(|s| *s > 0.0)?;
    Some(Exhibited {
        file: file.to_owned(),
        width: pixels("width")?,
        height: pixels("height")?,
        position,
        rotation: rotation.normalize(),
        scale,
    })
}
