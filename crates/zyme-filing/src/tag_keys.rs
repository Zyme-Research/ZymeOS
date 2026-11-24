//! Tag keys ([396]): a number key, pressed alone, tags a picture.
//!
//! The keys are 1–9 and 0, so ten tags can have one. Each key belongs to
//! one tag and each tag has at most one key: giving a key that another tag
//! holds moves it ([`Keys::give`] says which tag lost it), and giving a tag
//! a second key frees its first. The keys are the person's, not a folder's:
//! Files keeps them in `settings.json` (`zyme_settings::tags`), stored as
//! `{"3": "portrait"}`, so they're the same in every folder and outlive a
//! tag's last picture.
//!
//! A press is a toggle ([`toggle`]): it adds the tag unless every picture it
//! acts on has it already, and then it takes it off them all.
//!
//! A tag is matched without regard to case, as everywhere (`tags::same`),
//! and keeps the spelling it was given its key with.

use std::collections::BTreeMap;

use crate::tags;

/// The keys that tag, in the keyboard's order.
pub const KEYS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];

/// The key a key press is, when it's one of [`KEYS`]: its text a single
/// digit, and no modifier held (Shift, Ctrl, Alt or the logo key make it a
/// different press).
pub fn key_of(text: &str, modified: bool) -> Option<char> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(key), None) if !modified && KEYS.contains(&key) => Some(key),
        _ => None,
    }
}

/// Which tag holds which key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keys {
    held: BTreeMap<char, String>,
}

impl Keys {
    /// The keys as stored: key → tag. Anything that isn't one of [`KEYS`],
    /// an empty tag, and a tag a lower key already holds are passed over.
    pub fn from_stored(stored: &BTreeMap<String, String>) -> Keys {
        let mut keys = Keys::default();
        for key in KEYS {
            let Some(tag) = stored.get(key.to_string().as_str()).and_then(|tag| tags::clean(tag)) else { continue };
            if keys.key_for(&tag).is_none() {
                keys.held.insert(key, tag);
            }
        }
        keys
    }

    /// The keys to store: key → tag.
    pub fn stored(&self) -> BTreeMap<String, String> {
        self.held.iter().map(|(key, tag)| (key.to_string(), tag.clone())).collect()
    }

    /// The tag `key` is on.
    pub fn tag(&self, key: char) -> Option<&str> {
        self.held.get(&key).map(String::as_str)
    }

    /// The key `tag` has, in any case.
    pub fn key_for(&self, tag: &str) -> Option<char> {
        self.held.iter().find(|(_, held)| tags::same(held, tag)).map(|(&key, _)| key)
    }

    /// Every key held, in the keyboard's order (1 first, 0 last).
    pub fn held(&self) -> impl Iterator<Item = (char, &str)> {
        KEYS.into_iter().filter_map(|key| self.tag(key).map(|tag| (key, tag)))
    }

    /// Gives `key` to `tag`, which loses any key it had. Returns the other
    /// tag that held `key`, which has none now.
    pub fn give(&mut self, key: char, tag: &str) -> Option<String> {
        if !KEYS.contains(&key) {
            return None;
        }
        if let Some(had) = self.key_for(tag) {
            self.held.remove(&had);
        }
        self.held.insert(key, tag.to_owned()).filter(|lost| !tags::same(lost, tag))
    }

    /// Takes `tag`'s key away (Clear key; and a deleted tag's, so it drops
    /// its key with it). Returns the key it had.
    pub fn forget(&mut self, tag: &str) -> Option<char> {
        let key = self.key_for(tag)?;
        self.held.remove(&key);
        Some(key)
    }

    /// A tag renamed: its key goes with it. True when it had one.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        let Some(key) = self.key_for(from) else { return false };
        self.give(key, to);
        true
    }
}

/// What a press does to the pictures it acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Add,
    Remove,
}

/// The toggle rule, from whether each picture has the tag already: adds it
/// unless every one has it, else takes it off them all. `None` with no
/// pictures to act on.
pub fn toggle(has: impl IntoIterator<Item = bool>) -> Option<Toggle> {
    let mut any = false;
    for has in has {
        if !has {
            return Some(Toggle::Add);
        }
        any = true;
    }
    any.then_some(Toggle::Remove)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_number_is_a_key() {
        assert_eq!(key_of("3", false), Some('3'));
        assert_eq!(key_of("0", false), Some('0'));
        assert_eq!(key_of("3", true), None, "Ctrl+3 is another press");
        assert_eq!(key_of("a", false), None, "letters aren't used");
        assert_eq!(key_of("33", false), None);
        assert_eq!(key_of("", false), None);
    }

    #[test]
    fn a_key_given_again_moves_and_says_who_lost_it() {
        let mut keys = Keys::default();
        assert_eq!(keys.give('3', "portrait"), None);
        assert_eq!(keys.tag('3'), Some("portrait"));
        assert_eq!(keys.key_for("PORTRAIT"), Some('3'), "in any case");

        // 3 moves to landscape; portrait has no key now.
        assert_eq!(keys.give('3', "landscape").as_deref(), Some("portrait"));
        assert_eq!(keys.tag('3'), Some("landscape"));
        assert_eq!(keys.key_for("portrait"), None);

        // A tag given a second key frees its first.
        keys.give('1', "portrait");
        assert_eq!(keys.give('2', "portrait"), None);
        assert_eq!((keys.tag('1'), keys.tag('2')), (None, Some("portrait")));

        // Given its own key again, it loses nothing.
        assert_eq!(keys.give('2', "Portrait"), None);
        assert_eq!(keys.held().collect::<Vec<_>>(), [('2', "Portrait"), ('3', "landscape")]);
        assert_eq!(keys.give('x', "nope"), None);
        assert_eq!(keys.key_for("nope"), None, "only numbers are keys");
    }

    #[test]
    fn forget_rename_and_the_stored_form() {
        let mut keys = Keys::default();
        keys.give('0', "sky");
        keys.give('9', "paper");
        assert_eq!(keys.held().map(|(key, _)| key).collect::<String>(), "90", "0 comes last, as on the keyboard");
        assert!(keys.rename("Paper", "torn paper"));
        assert_eq!(keys.tag('9'), Some("torn paper"));
        assert!(!keys.rename("nothing", "else"));
        assert_eq!(keys.forget("SKY"), Some('0'));
        assert_eq!(keys.forget("sky"), None);

        let stored = keys.stored();
        assert_eq!(stored, BTreeMap::from([("9".to_owned(), "torn paper".to_owned())]));
        assert_eq!(Keys::from_stored(&stored), keys);

        // What can't be a key is passed over; a tag twice keeps its lower key.
        let odd = BTreeMap::from([
            ("1".to_owned(), "twice".to_owned()),
            ("2".to_owned(), "TWICE".to_owned()),
            ("3".to_owned(), "  ".to_owned()),
            ("a".to_owned(), "letter".to_owned()),
        ]);
        let read = Keys::from_stored(&odd);
        assert_eq!(read.held().collect::<Vec<_>>(), [('1', "twice")]);
    }

    #[test]
    fn a_press_adds_unless_every_picture_has_it() {
        assert_eq!(toggle([false]), Some(Toggle::Add));
        assert_eq!(toggle([true]), Some(Toggle::Remove));
        assert_eq!(toggle([true, false, true]), Some(Toggle::Add), "some have it: added to the rest");
        assert_eq!(toggle([true, true, true]), Some(Toggle::Remove), "all have it: taken off all");
        assert_eq!(toggle([]), None, "nothing to act on");
    }
}
