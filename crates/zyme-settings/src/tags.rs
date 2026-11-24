//! The `"tags"` area ([396]): which tag each of Files' number keys is on,
//! the person's and not a folder's, so they're the same in every folder and
//! outlive a tag's last picture. Files writes it (the TAGS list's **Set
//! key…** and **Clear key**) and follows it; Settings has no page for it.
//!
//! ```json
//! "tags": { "keys": { "3": "portrait", "0": "sky" } }
//! ```
//!
//! Each a key, `1` to `9` or `0`, and the tag it's on, spelled as it was
//! given. Nothing saved is no keys. What the keys mean (a key given again
//! moves, the toggle a press is) is `zyme_filing::tag_keys`; this is only
//! where they're kept. The library half: no UI toolkit.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "tags";
/// Its field holding the keys.
pub const KEYS: &str = "keys";

/// The keys stored, key → tag. Nothing saved, or a field that isn't an
/// object, is none; an entry that isn't a string is passed over.
pub fn keys(settings: &Settings) -> BTreeMap<String, String> {
    let Some(Value::Object(stored)) = settings.get(AREA, KEYS) else { return BTreeMap::new() };
    stored.iter().filter_map(|(key, tag)| Some((key.clone(), tag.as_str()?.to_owned()))).collect()
}

/// Stores `keys` whole; none takes the field out (and the area with it when
/// nothing else is in it).
pub fn set_keys(settings: &mut Settings, keys: &BTreeMap<String, String>) {
    if keys.is_empty() {
        settings.remove(AREA, KEYS);
    } else {
        let stored = keys.iter().map(|(key, tag)| (key.clone(), Value::from(tag.as_str()))).collect();
        settings.set(AREA, KEYS, Value::Object(stored));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_kept_whole_and_none_leaves_no_area() {
        let mut settings = Settings::default();
        assert!(keys(&settings).is_empty(), "nothing saved: no keys");
        let two = BTreeMap::from([("3".to_owned(), "portrait".to_owned()), ("0".to_owned(), "sky".to_owned())]);
        set_keys(&mut settings, &two);
        assert_eq!(keys(&settings), two);

        // Written whole: a key taken away is gone, not merged back.
        let one = BTreeMap::from([("0".to_owned(), "sky".to_owned())]);
        set_keys(&mut settings, &one);
        assert_eq!(keys(&settings), one);
        let read = Settings::from_json(&settings.to_json()).expect("json");
        assert_eq!(keys(&read), one);

        set_keys(&mut settings, &BTreeMap::new());
        assert!(settings.section(AREA).is_none(), "no keys: no area");

        // Whatever else is there survives; what isn't a tag is passed over.
        let odd = Settings::from_json(br#"{"tags": {"keys": {"1": "paper", "2": 7}, "later": true}}"#).expect("json");
        assert_eq!(keys(&odd), BTreeMap::from([("1".to_owned(), "paper".to_owned())]));
        let mut kept = odd.clone();
        set_keys(&mut kept, &BTreeMap::new());
        assert_eq!(kept.get(AREA, "later"), Some(&Value::Bool(true)));
        let broken = Settings::from_json(br#"{"tags": {"keys": "nonsense"}}"#).expect("json");
        assert!(keys(&broken).is_empty());
    }
}
