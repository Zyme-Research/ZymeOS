//! The guide's first-run memory ([435]), Zyme Draw's `guideSeen`: the
//! session, the deck editor and Foundry each open their guide page by themselves
//! once per machine, the first time they're visited, then only from their
//! `guide` links. Deck's guide is Docs (`docs/deck/`), so this only says
//! which page and whether it has been seen; the window starts Docs.
//!
//! "Seen" is kept in Deck's settings file (`deck.json`, its `guide_seen`
//! key: an object of `true`s by Zyme Draw's page names, `session`,
//! `deckEditor` and `foundry`), where Zyme Draw keeps `zyme-guide-seen:<page>` in its
//! `localStorage`. A page counts as seen once Docs has been started on it,
//! by itself or from its link. As Zyme Draw errs quiet when storage is
//! unavailable, so does this: with no settings file to keep it in, or one
//! that can't be read, every page counts as seen, rather than Docs opening
//! at every session.

use std::io;
use std::path::Path;

use zyme_io::settings::{self, Value};

/// The key in Deck's settings file that holds what has been seen.
const SEEN: &str = "guide_seen";

/// An area with a guide page of its own that opens itself once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// A session, from Begin session on: the header's `guide`.
    Session,
    /// The deck editor: its header's `guide`.
    Editor,
    /// Foundry ([367]), from its door on: the header's `guide` there.
    Foundry,
}

impl Area {
    /// Its page in Docs.
    pub fn page(self) -> &'static str {
        match self {
            Area::Session => "deck/session",
            Area::Editor => "deck/editor",
            Area::Foundry => "deck/foundry",
        }
    }

    /// Its name in `guide_seen`: Zyme Draw's page id.
    fn key(self) -> &'static str {
        match self {
            Area::Session => "session",
            Area::Editor => "deckEditor",
            Area::Foundry => "foundry",
        }
    }
}

/// The area's page has been seen on this machine. A settings file not
/// written yet has seen nothing; no settings file at all, or one that can't
/// be read, has seen everything.
pub fn seen(settings: Option<&Path>, area: Area) -> bool {
    let Some(file) = settings else { return true };
    if !file.exists() {
        return false;
    }
    let Some(stored) = settings::read(file) else { return true };
    stored.get(SEEN).and_then(|seen| seen.get(area.key())).and_then(Value::as_bool).unwrap_or(false)
}

/// The area's page marked seen, keeping what else was.
pub fn mark(settings: Option<&Path>, area: Area) -> io::Result<()> {
    let file = settings.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no settings file"))?;
    let mut seen = settings::read(file)
        .and_then(|stored| stored.get(SEEN).filter(|seen| seen.is_object()).cloned())
        .unwrap_or_else(|| Value::Object(Default::default()));
    if let Some(object) = seen.as_object_mut() {
        object.insert(area.key().to_owned(), Value::Bool(true));
    }
    settings::store(file, SEEN, Some(seen))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_area_is_seen_once_marked_and_kept_beside_the_rest() {
        let dir = std::env::temp_dir().join(format!("zyme-deck-guide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("deck.json");
        // Nothing written yet: nothing seen.
        assert!(!seen(Some(&file), Area::Session) && !seen(Some(&file), Area::Editor));
        settings::store(&file, "decks", Some(Value::Array(Vec::new()))).expect("decks");
        assert!(!seen(Some(&file), Area::Session));
        mark(Some(&file), Area::Session).expect("marked");
        assert!(seen(Some(&file), Area::Session) && !seen(Some(&file), Area::Editor));
        mark(Some(&file), Area::Editor).expect("marked");
        assert!(seen(Some(&file), Area::Session) && seen(Some(&file), Area::Editor));
        let stored = settings::read(&file).expect("read");
        assert!(stored.get("decks").is_some(), "the saved decks stay");
        assert_eq!(stored[SEEN]["deckEditor"], Value::Bool(true));
        // A file that can't be read errs quiet, as no file to keep it in.
        std::fs::write(&file, "not json").expect("spoilt");
        assert!(seen(Some(&file), Area::Session));
        assert!(seen(None, Area::Editor));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
