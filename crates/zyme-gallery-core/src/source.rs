//! The two seams a host fills in: where pictures come from and where the
//! saved state goes. Nothing in this crate touches the disk.

use std::fmt;
use std::sync::Arc;

use crate::scene::Tier;

/// A picture's stable identity. For a folder this is the file name, which is
/// also the key in the saved state.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PictureId(Arc<str>);

impl PictureId {
    pub fn new(id: &str) -> Self {
        Self(Arc::from(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PictureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A picture and its intrinsic pixel dimensions (after any EXIF rotation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub id: PictureId,
    pub width: u32,
    pub height: u32,
}

/// A change in the set of pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureChange {
    Added(Picture),
    Removed(PictureId),
}

/// Why a source or store call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError(pub String);

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SourceError {}

/// Where pictures come from. Replaces the dev server's `/api/images`,
/// `/api/events` and `/gallery-images/<file>?tier=` routes.
pub trait PictureSource: Send + Sync {
    /// The current set, in the order piles should fill (a folder sorts by
    /// name). Pictures that cannot be read are left out.
    fn list(&self) -> Result<Vec<Picture>, SourceError>;

    /// Changes since the last call (or since `list`). Never reports a picture
    /// `list` already returned. Called once per frame; must not block.
    fn poll_changes(&self) -> Vec<PictureChange>;

    /// Encoded bytes (PNG, JPEG or WebP) of one picture at a tier: longest
    /// edge at most 256 px for [`Tier::Thumb`], 1024 px for [`Tier::Full`].
    /// May block; it is called from worker threads.
    fn bytes(&self, id: &PictureId, tier: Tier) -> Result<Vec<u8>, SourceError>;
}

/// Where the saved state goes. Replaces `GET` / `POST /api/state`. The text is
/// the version-1 `state.json` document; the store does not interpret it.
pub trait StateStore {
    /// The stored document, or `None` if there is none or it cannot be read.
    fn load(&mut self) -> Option<String>;

    /// Replace the stored document.
    fn save(&mut self, json: &str) -> Result<(), SourceError>;
}

/// A state store that keeps the document in memory. For hosts that do not
/// persist the layout, and for tests. Clones share the same document.
#[derive(Debug, Clone, Default)]
pub struct MemoryStore(Arc<std::sync::Mutex<Option<String>>>);

impl MemoryStore {
    /// A store already holding `json`.
    pub fn with(json: &str) -> Self {
        Self(Arc::new(std::sync::Mutex::new(Some(json.to_owned()))))
    }

    /// The document last saved, if any.
    pub fn document(&self) -> Option<String> {
        self.0.lock().ok().and_then(|guard| guard.clone())
    }
}

impl StateStore for MemoryStore {
    fn load(&mut self) -> Option<String> {
        self.document()
    }

    fn save(&mut self, json: &str) -> Result<(), SourceError> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| SourceError("memory store is poisoned".into()))?;
        *guard = Some(json.to_owned());
        Ok(())
    }
}
