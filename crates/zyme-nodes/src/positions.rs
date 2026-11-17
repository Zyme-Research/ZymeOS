//! Where nodes were put by hand, the zoom and pan they were last seen at,
//! and the folders added from empty space: `<config>/zyme/nodes.json`, the
//! app's own setting. Moving a node or the view changes how the graph is
//! drawn, never what it says, and a folder added is on the map without any
//! app using it, so none of this is ever `io.json`.
//!
//! ```json
//! {
//!   "apps": { "promise": [320.0, 124.0] },
//!   "folders": { "/home/user/Zyme": [40.0, 124.0] },
//!   "added": ["/home/user/Pictures/refs"],
//!   "view": { "zoom": 0.8, "pan": [-120.0, 40.0] }
//! }
//! ```
//!
//! Apps are keyed by slug and folders by path, as `io.json` names them,
//! at the graph's own coordinates (100%), so a place is the same at any
//! zoom. A position whose node has gone is kept, so the node comes back
//! where it was if it returns. `added` lists the folders put on the graph
//! by Add folder… ([271]): each stays a node, wired or not, until it's
//! removed from Nodes; the folder on disk is never touched.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::camera::Camera;
use crate::graph::NodeKey;
use crate::layout::Point;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Positions {
    #[serde(default)]
    apps: BTreeMap<String, [f32; 2]>,
    #[serde(default)]
    folders: BTreeMap<PathBuf, [f32; 2]>,
    /// The folders added from empty space, on the graph wired or not.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    added: BTreeSet<PathBuf>,
    /// The zoom and pan as the window was closed; none before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<Camera>,
}

impl Positions {
    /// The user's file: `<config>/zyme/nodes.json`.
    pub fn path() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("zyme").join("nodes.json"))
    }

    /// What `path` holds. None there, or one that can't be read, places
    /// everything automatically (and the second says so on stderr).
    pub fn load(path: &Path) -> Positions {
        let read = fs::read(path).and_then(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other));
        match read {
            Ok(positions) => positions,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Positions::default(),
            Err(e) => {
                eprintln!("zyme-nodes: can't read {}: {e}", path.display());
                Positions::default()
            }
        }
    }

    /// Writes beside the target and renames, so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        fs::write(&temp, json + "\n")?;
        fs::rename(&temp, path)
    }

    pub fn get(&self, key: &NodeKey) -> Option<Point> {
        let [x, y] = *match key {
            NodeKey::App(slug) => self.apps.get(slug),
            NodeKey::Folder(path) => self.folders.get(path),
        }?;
        Some(Point { x, y })
    }

    /// Puts `key` at `at`, to the whole pixel. Returns whether that moved it.
    pub fn set(&mut self, key: &NodeKey, at: Point) -> bool {
        let at = [at.x.round(), at.y.round()];
        let before = match key {
            NodeKey::App(slug) => self.apps.insert(slug.clone(), at),
            NodeKey::Folder(path) => self.folders.insert(path.clone(), at),
        };
        before != Some(at)
    }

    /// The folders added from empty space.
    pub fn added(&self) -> &BTreeSet<PathBuf> {
        &self.added
    }

    /// Lists `folder` as added. Returns whether it wasn't already.
    pub fn add(&mut self, folder: PathBuf) -> bool {
        self.added.insert(folder)
    }

    /// Takes `folder` off the added list. Returns whether it was on it.
    pub fn remove(&mut self, folder: &Path) -> bool {
        self.added.remove(folder)
    }

    /// Forgets every position: Re-arrange. The view and the folders added
    /// are kept: Re-arrange moves nodes, it doesn't take any away.
    pub fn clear(&mut self) {
        self.apps.clear();
        self.folders.clear();
    }

    /// The zoom and pan last kept, if they can be used.
    pub fn view(&self) -> Option<Camera> {
        self.view.map(Camera::sane)
    }

    /// Keeps `camera` as the view. Returns whether that changed it.
    pub fn set_view(&mut self, camera: Camera) -> bool {
        self.view.replace(camera) != Some(camera)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_round_trip() {
        let dir = std::env::temp_dir().join(format!("zyme-nodes-positions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("zyme/nodes.json");
        assert_eq!(Positions::load(&path), Positions::default(), "none yet");

        let mut positions = Positions::default();
        let promise = NodeKey::App("promise".into());
        let default = NodeKey::Folder("/home/user/Zyme".into());
        assert!(positions.set(&promise, Point { x: 320.4, y: 124.6 }));
        assert!(!positions.set(&promise, Point { x: 320.0, y: 125.0 }), "the same pixel");
        assert!(positions.set(&default, Point { x: -40.0, y: 10.0 }));
        positions.save(&path).expect("save");

        let loaded = Positions::load(&path);
        assert_eq!(loaded, positions);
        assert_eq!(loaded.get(&promise), Some(Point { x: 320.0, y: 125.0 }));
        assert_eq!(loaded.get(&default), Some(Point { x: -40.0, y: 10.0 }));
        assert_eq!(loaded.get(&NodeKey::App("other".into())), None);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).expect("file")).expect("json");
        assert_eq!(json["folders"]["/home/user/Zyme"][0], -40.0);

        // The view, kept beside the positions and through a clear.
        let mut cleared = loaded;
        assert_eq!(cleared.view(), None);
        let camera = Camera { zoom: 0.5, pan: [-20.0, 30.0] };
        assert!(cleared.set_view(camera));
        assert!(!cleared.set_view(camera), "the same view");
        cleared.save(&path).expect("save");
        assert_eq!(Positions::load(&path).view(), Some(camera));
        cleared.clear();
        assert_eq!(cleared.get(&promise), None);
        assert_eq!(cleared.view(), Some(camera));

        // Folders added, kept through a clear and between runs; none
        // writes no key, so a file from before reads the same.
        assert!(!fs::read_to_string(&path).expect("file").contains("added"));
        let refs = PathBuf::from("/home/user/Pictures/refs");
        assert!(cleared.add(refs.clone()));
        assert!(!cleared.add(refs.clone()), "listed once");
        cleared.clear();
        cleared.save(&path).expect("save");
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).expect("file")).expect("json");
        assert_eq!(json["added"][0], "/home/user/Pictures/refs");
        let mut loaded = Positions::load(&path);
        assert_eq!(loaded.added().iter().collect::<Vec<_>>(), [&refs]);
        assert!(loaded.remove(&refs));
        assert!(!loaded.remove(&refs), "gone already");
        assert!(loaded.added().is_empty());

        // A spoilt file places everything automatically.
        fs::write(&path, "{ nope").expect("spoil");
        assert_eq!(Positions::load(&path), Positions::default());
        let _ = fs::remove_dir_all(&dir);
    }
}
