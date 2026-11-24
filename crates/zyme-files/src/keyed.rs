//! [`TagKeys`]: the number keys that tag ([396]), as Files keeps them.
//!
//! Which tag each key 1–9 and 0 is on is the person's, not a folder's, so
//! it lives in `settings.json`'s `"tags"` area (`zyme_settings::tags`), not
//! in any `.zyme-library.json`: the same keys in every folder and every
//! Files window, kept when a tag's last picture is untagged. Each change
//! reads the file afresh and writes it back (`Store::change`), so two
//! windows keep each other's keys, and the tick follows the file by its
//! stamp, so a key given in one window shows in the other. What the keys
//! mean (a key given again moves, a press is a toggle) is
//! `zyme_filing::tag_keys`.

use zyme_filing::tag_keys::Keys;
use zyme_settings::Store;
use zyme_settings::store::Stamp;

/// The Keys sheet's rows (`?`), before the number keys each tag has.
pub(crate) const SHEET: [(&str, &str); 14] = [
    ("Enter", "Open"),
    ("Space", "Large view; ← → step through"),
    ("Backspace", "Up a folder (Alt + ↑ too)"),
    ("Alt + ← →", "Back, forward"),
    ("Ctrl + 1, 2", "List, grid"),
    ("Ctrl + F", "Filter"),
    ("Ctrl + H", "Hidden files"),
    ("Ctrl + C, X, V", "Copy, cut, paste"),
    ("Ctrl + Shift + N", "New folder"),
    ("F2", "Rename"),
    ("Delete", "Move to trash"),
    ("F3, Tab", "Split, switch pane"),
    ("I", "Inspector"),
    ("1 … 9, 0", "Tag or untag: give a tag its key in TAGS, right-click ▸ Set key…"),
];

pub(crate) struct TagKeys {
    /// `settings.json`; none keeps the keys in memory alone (a window in a
    /// test that's given no store, and the pickers, which have no keys).
    store: Option<Store>,
    /// The file when it was last read.
    stamp: Option<Stamp>,
    keys: Keys,
}

impl TagKeys {
    /// The keys `store` holds, read now.
    pub(crate) fn new(store: Option<Store>) -> Self {
        let mut keys = TagKeys { store, stamp: None, keys: Keys::default() };
        keys.read();
        keys
    }

    /// The keys as last read.
    pub(crate) fn keys(&self) -> &Keys {
        &self.keys
    }

    /// The tick: read again if the file changed. True when the keys did.
    pub(crate) fn refresh(&mut self) -> bool {
        let Some(store) = &self.store else { return false };
        if Stamp::of(store.file()) == self.stamp {
            return false;
        }
        let before = std::mem::take(&mut self.keys);
        self.read();
        self.keys != before
    }

    fn read(&mut self) {
        let Some(store) = &self.store else { return };
        self.stamp = Stamp::of(store.file());
        // A file that can't be read is no keys until it can; it's never
        // written over blind (`change` refuses it).
        if let Ok(settings) = store.read() {
            self.keys = Keys::from_stored(&zyme_settings::tags::keys(&settings));
        }
    }

    /// Changes the keys as the file has them now, and writes them back.
    /// `edit`'s answer, or why the file couldn't be written.
    pub(crate) fn change<T>(&mut self, edit: impl FnOnce(&mut Keys) -> T) -> Result<T, String> {
        let Some(store) = &self.store else { return Ok(edit(&mut self.keys)) };
        let mut answer = None;
        let mut keys = Keys::default();
        store
            .change(|settings| {
                keys = Keys::from_stored(&zyme_settings::tags::keys(settings));
                answer = Some(edit(&mut keys));
                zyme_settings::tags::set_keys(settings, &keys.stored());
            })
            .map_err(|err| format!("can't keep the tag keys in {}: {err}", store.file().display()))?;
        self.stamp = Stamp::of(store.file());
        self.keys = keys;
        answer.ok_or_else(|| "the tag keys weren't changed".to_owned())
    }
}
