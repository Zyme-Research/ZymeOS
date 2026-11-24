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
//!
//! The tags made in TAGS before any picture has them ([397], New tag…) are
//! the person's in the same way, so they're kept beside the keys, in the
//! same area's `"made"` field (`{"made": ["sky"]}`), read and written with
//! them: `zyme_settings::tags` knows only the keys, so the field is set
//! through `Settings`' own `get` and `set`, and the area keeps it whatever
//! else changes there. What a made tag is (listed with a count of 0 until
//! deleted) is `zyme_filing::tags::Made`.

use serde_json::Value;
use zyme_filing::tag_keys::Keys;
use zyme_filing::tags::Made;
use zyme_settings::store::Stamp;
use zyme_settings::{Settings, Store};

/// The `"tags"` area's field holding the made tags.
const MADE: &str = "made";

/// The made tags as `settings` stores them; nothing, or a field that isn't
/// a list, is none.
fn made_of(settings: &Settings) -> Made {
    let Some(Value::Array(stored)) = settings.get(zyme_settings::tags::AREA, MADE) else { return Made::default() };
    let names: Vec<&str> = stored.iter().filter_map(Value::as_str).collect();
    Made::from_stored(&names)
}

/// Stores `made` whole; none takes the field out.
fn set_made(settings: &mut Settings, made: &Made) {
    if made.names().is_empty() {
        settings.remove(zyme_settings::tags::AREA, MADE);
    } else {
        let names = made.names().iter().map(|tag| Value::from(tag.as_str())).collect();
        settings.set(zyme_settings::tags::AREA, MADE, Value::Array(names));
    }
}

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
    /// The tags made in TAGS ([397]).
    made: Made,
}

impl TagKeys {
    /// The keys `store` holds, read now.
    pub(crate) fn new(store: Option<Store>) -> Self {
        let mut keys = TagKeys { store, stamp: None, keys: Keys::default(), made: Made::default() };
        keys.read();
        keys
    }

    /// The keys as last read.
    pub(crate) fn keys(&self) -> &Keys {
        &self.keys
    }

    /// The made tags as last read.
    pub(crate) fn made(&self) -> &Made {
        &self.made
    }

    /// The tick: read again if the file changed. True when the keys did.
    pub(crate) fn refresh(&mut self) -> bool {
        let Some(store) = &self.store else { return false };
        if Stamp::of(store.file()) == self.stamp {
            return false;
        }
        let before = (std::mem::take(&mut self.keys), std::mem::take(&mut self.made));
        self.read();
        (&self.keys, &self.made) != (&before.0, &before.1)
    }

    fn read(&mut self) {
        let Some(store) = &self.store else { return };
        self.stamp = Stamp::of(store.file());
        // A file that can't be read is no keys until it can; it's never
        // written over blind (`change` refuses it).
        if let Ok(settings) = store.read() {
            self.keys = Keys::from_stored(&zyme_settings::tags::keys(&settings));
            self.made = made_of(&settings);
        }
    }

    /// Changes the keys and the made tags as the file has them now, and
    /// writes them back. `edit`'s answer, or why the file couldn't be
    /// written.
    pub(crate) fn change<T>(&mut self, edit: impl FnOnce(&mut Keys, &mut Made) -> T) -> Result<T, String> {
        let Some(store) = &self.store else { return Ok(edit(&mut self.keys, &mut self.made)) };
        let mut answer = None;
        let (mut keys, mut made) = (Keys::default(), Made::default());
        store
            .change(|settings| {
                keys = Keys::from_stored(&zyme_settings::tags::keys(settings));
                made = made_of(settings);
                answer = Some(edit(&mut keys, &mut made));
                zyme_settings::tags::set_keys(settings, &keys.stored());
                set_made(settings, &made);
            })
            .map_err(|err| format!("can't keep the tag keys in {}: {err}", store.file().display()))?;
        self.stamp = Stamp::of(store.file());
        self.keys = keys;
        self.made = made;
        answer.ok_or_else(|| "the tag keys weren't changed".to_owned())
    }
}
