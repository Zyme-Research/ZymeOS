//! [`Settings`]: what Files remembers between launches, in `files.json`.

use crate::*;

/// Where a remembered pane was: a folder, or the trash.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Remembered {
    Folder(PathBuf),
    Trash,
}

impl Remembered {
    pub(crate) fn location(&self) -> Location {
        match self {
            Remembered::Folder(dir) => Location::Folder(dir.clone()),
            Remembered::Trash => Location::Trash,
        }
    }
}

/// What `zyme-files` remembers between launches, in
/// `<config>/zyme/files.json`: whether the window was split, and then where
/// each pane was and which was active; each folder's list or grid, for the
/// folders it was chosen for; and the grid's picture size, one for every
/// folder. A single window opens where it's asked to, or at home. And
/// whether the inspector's METADATA is folded away, the person's places once
/// they've changed them, and which sidebar sections are folded. Fields it
/// doesn't know (a newer Files') are kept as they are.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Settings {
    #[serde(default)]
    pub(crate) split: bool,
    #[serde(default)]
    pub(crate) panes: Vec<Remembered>,
    #[serde(default)]
    pub(crate) active: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) views: BTreeMap<PathBuf, Layout>,
    #[serde(default = "default_size")]
    pub(crate) size: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) metadata_folded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) places: Option<Vec<Remembered>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) places_folded: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) elsewhere_folded: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) tags_folded: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) drives_folded: bool,
    #[serde(flatten)]
    pub(crate) other: serde_json::Map<String, serde_json::Value>,
}

/// Which of the sidebar's sections are folded away.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Folded {
    pub(crate) places: bool,
    pub(crate) elsewhere: bool,
    pub(crate) tags: bool,
    pub(crate) drives: bool,
}

pub(crate) fn default_size() -> u32 {
    DEFAULT_SIZE
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            split: false,
            panes: Vec::new(),
            active: 0,
            views: BTreeMap::new(),
            size: DEFAULT_SIZE,
            metadata_folded: false,
            places: None,
            places_folded: false,
            elsewhere_folded: false,
            tags_folded: false,
            drives_folded: false,
            other: serde_json::Map::new(),
        }
    }
}

impl Settings {
    /// `<config>/zyme/files.json`, beside the other apps' settings.
    pub(crate) fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|config| config.join("zyme").join("files.json"))
    }

    /// What was saved at `path`; nothing if it's missing or unreadable.
    pub(crate) fn load(path: &Path) -> Option<Settings> {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }

    /// Writes them to `path`, whole or not at all.
    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let partial = path.with_extension("json.partial");
        std::fs::write(&partial, json)?;
        std::fs::rename(&partial, path)
    }

    /// The remembered split, if the window was split.
    pub(crate) fn split_panes(&self) -> Option<(&[Remembered], usize)> {
        (self.split && self.panes.len() == 2).then_some((self.panes.as_slice(), self.active.min(1)))
    }
}
